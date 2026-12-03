#![allow(clippy::result_large_err, clippy::too_many_arguments)]

use regex::Regex;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use steel_core::parser::ast::{Atom, Define, ExprKind, Let};
use steel_core::parser::parser::Parser;
use steel_core::parser::span::Span;
use steel_core::parser::tokens::TokenType;
use steel_core::rvals::SteelVal;

use crate::component_placement::{
    solve_mate, validate_port_compatibility, AuthoredPlacementEvidence, MateModifiers,
    MateNormalMode, MirrorAxis, PlacementFrame,
};
use crate::core_ir::{
    parse_core_edge_selector_payload, parse_core_face_selector_payload, AnalysisClauseId,
    AnalysisId, CompilerError, CompilerErrorKind, CoreAnalysisClause, CoreAnalysisClauseKind,
    CoreAnalysisDecl, CoreAnalysisKind, CoreAnalysisLocalRefinement, CoreAnalysisScalarExpr,
    CoreArrayOp, CoreBinding, CoreBooleanOp, CoreFeatureDecl, CoreFrameOp, CoreKeywordArg,
    CoreLiteral, CoreMetaOp, CoreMetadataValue, CoreNode, CoreNodeKind, CoreOperation,
    CoreParameter, CoreParameterConstraints, CoreParameterKind, CoreParameterValue, CorePart,
    CorePathOp, CorePreviewPartOffset, CorePreviewViewDecl, CorePrimitive, CoreProgram,
    CoreProgramConstraints, CoreReference, CoreRelationConstraint, CoreRelationExprOp,
    CoreRelationOperand, CoreRelationOperator, CoreResult, CoreSelectorPayload,
    CoreSelectorTagDecl, CoreSelectorTagKind, CoreShapeBinding, CoreSurfaceOp, CoreSymbol,
    CoreTransformOp, CoreValueKind, CoreVerifyClause, CoreVerifySection, CoreVerifyValue, NodeId,
    ParamId, PartId, ProgramId, SourceFileId, SourceSpan,
};
use crate::deterministic as ecky_deterministic;

use super::bootstrap;

#[cfg(not(target_arch = "wasm32"))]
const ECKY_COMPILE_STACK_SIZE: usize = 32 * 1024 * 1024;
const ECKY_SOURCE_MAX_BYTES: usize = 512 * 1024;
const ECKY_SOURCE_MAX_LIST_FORMS: usize = 20_000;
const ECKY_SOURCE_MAX_PAREN_DEPTH: usize = 256;
pub const MAX_MESH_LITERAL_VERTICES: usize = 100_000;
pub const MAX_MESH_LITERAL_TRIANGLES: usize = 200_000;

/// Internal representation of a component clause in the compiler's AST.
/// Tracks the role of a component (root for model, output for part/feature, library for define-component)
/// and the original spelling for emit and compatibility.
///
/// Spelling is carried per-clause (see `ExpandedModelClause::component`) and never stored
/// globally: compilations can run concurrently, and emit derives part/feature spelling
/// from `CoreProgram::feature_decls`, which is per-program.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)] // Library role and clause tagging are consumed by define-component (T2).
struct ComponentClause {
    role: ComponentRole,
    spelling: String,
}

/// Role of a component in the AST:
/// - Root: the model itself, from `(model ...)`
/// - Output: a part or feature, from `(part ...)` or `(feature ...)`
/// - Library: a reusable component definition, from `(define-component ...)` (T2)
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)]
enum ComponentRole {
    Root,
    Output,
    Library,
}

fn selector_payload_for_keyword(
    name: &str,
    value: &CoreNode,
) -> CoreResult<Option<CoreSelectorPayload>> {
    if let Some(tag_name) = selector_tag_reference_name(value) {
        return Ok(match name {
            "edges" => Some(CoreSelectorPayload::EdgeTargetIds(vec![format!(
                "tag:{tag_name}"
            )])),
            "faces" => Some(CoreSelectorPayload::FaceTargetIds(vec![format!(
                "tag:{tag_name}"
            )])),
            _ => None,
        });
    }

    let selector = match &value.kind {
        CoreNodeKind::Literal(CoreLiteral::Text(text)) => text.as_str(),
        CoreNodeKind::Literal(CoreLiteral::Symbol(symbol)) => match symbol {
            CoreSymbol::Start => "start",
            CoreSymbol::End => "end",
            CoreSymbol::Xy => "xy",
            CoreSymbol::Yz => "yz",
            CoreSymbol::Xz => "xz",
            CoreSymbol::Min => "min",
            CoreSymbol::Center => "center",
            CoreSymbol::Max => "max",
        },
        _ => return Ok(None),
    };
    // A malformed selector string is an authoring error: surface the parser's
    // specific message (with the shared selector help) at compile time instead
    // of degrading to a generic expr keyword that fails later.
    match name {
        "edges" => parse_core_edge_selector_payload(selector).map(Some),
        "faces" => parse_core_face_selector_payload(selector).map(Some),
        _ => Ok(None),
    }
}

fn selector_tag_reference_name(value: &CoreNode) -> Option<&str> {
    let CoreNodeKind::Call { op, args, keywords } = &value.kind else {
        return None;
    };
    if !matches!(op, CoreOperation::Custom(name) if name == "tag")
        || !keywords.is_empty()
        || args.len() != 1
    {
        return None;
    }
    match &args[0].kind {
        CoreNodeKind::Reference(CoreReference::Local(name)) => Some(name.as_str()),
        CoreNodeKind::Literal(CoreLiteral::Text(name)) => Some(name.as_str()),
        _ => None,
    }
}

pub fn try_compile_to_legacy_source(source: &str) -> Option<CoreResult<String>> {
    match compile_to_legacy_source(source) {
        Ok(compiled) => Some(Ok(compiled)),
        Err(err) if should_fallback_to_legacy(source, &err) => None,
        Err(err) => Some(Err(err)),
    }
}

pub fn try_compile_to_core_program(source: &str) -> Option<CoreResult<CoreProgram>> {
    match compile_to_core_program(source) {
        Ok(program) => Some(Ok(program)),
        // Parse errors (syntax) are genuine and must never be swallowed by
        // legacy fallback — they mean the source is malformed, not that it
        // uses a different dialect.
        Err(err) if err.kind == CompilerErrorKind::Parse => Some(Err(err)),
        Err(err) if should_fallback_to_legacy(source, &err) => None,
        Err(err) => Some(Err(err)),
    }
}

pub fn compile_to_legacy_source(source: &str) -> CoreResult<String> {
    let program = compile_to_core_program(source)?;
    Ok(emit_program(&program))
}

fn core_program_within_node_budget(program: &CoreProgram, limit: usize) -> bool {
    let mut stack: Vec<&CoreNode> = Vec::new();
    for part in &program.parts {
        stack.push(&part.root);
    }
    let mut visited = 0usize;
    while let Some(node) = stack.pop() {
        visited += 1;
        if visited > limit {
            return false;
        }
        match &node.kind {
            CoreNodeKind::Literal(_) | CoreNodeKind::Reference(_) => {}
            CoreNodeKind::Build { bindings, result } => {
                for binding in bindings {
                    stack.push(&binding.value);
                }
                stack.push(result);
            }
            CoreNodeKind::Let { bindings, body } => {
                for binding in bindings {
                    stack.push(&binding.value);
                }
                stack.push(body);
            }
            CoreNodeKind::If {
                condition,
                then_branch,
                else_branch,
            } => {
                stack.push(condition);
                stack.push(then_branch);
                stack.push(else_branch);
            }
            CoreNodeKind::Call { args, keywords, .. } => {
                for arg in args {
                    stack.push(arg);
                }
                for keyword in keywords {
                    if let crate::core_ir::CoreKeywordValue::Expr(expr) = &keyword.value {
                        stack.push(expr);
                    }
                }
            }
            CoreNodeKind::Range { start, end } => {
                stack.push(start);
                stack.push(end);
            }
            CoreNodeKind::Map { sources, body, .. } => {
                for source in sources {
                    stack.push(source);
                }
                stack.push(body);
            }
            CoreNodeKind::Apply { args, list, .. } => {
                for arg in args {
                    stack.push(arg);
                }
                stack.push(list);
            }
            CoreNodeKind::List(items) | CoreNodeKind::Group(items) => {
                for item in items {
                    stack.push(item);
                }
            }
        }
    }
    true
}

pub fn compile_to_core_program(source: &str) -> CoreResult<CoreProgram> {
    const COMPILED_PROGRAM_CACHE_CAPACITY: usize = 4;
    const COMPILED_PROGRAM_CACHE_MAX_SOURCE_BYTES: usize = 256 * 1024;
    const COMPILED_PROGRAM_CACHE_MAX_NODES: usize = 4_096;
    static COMPILED_PROGRAM_CACHE: std::sync::OnceLock<
        std::sync::Mutex<std::collections::VecDeque<(String, CoreProgram)>>,
    > = std::sync::OnceLock::new();

    let cacheable_source = source.len() <= COMPILED_PROGRAM_CACHE_MAX_SOURCE_BYTES;
    if cacheable_source {
        let cache = COMPILED_PROGRAM_CACHE
            .get_or_init(|| std::sync::Mutex::new(std::collections::VecDeque::new()));
        if let Ok(guard) = cache.lock() {
            if let Some((_, program)) = guard.iter().rev().find(|(cached, _)| cached == source) {
                return Ok(program.clone());
            }
        }
    }

    validate_source_budget_before_steel(source)?;
    let program = compile_to_core_program_on_guarded_stack(source)?;
    if cacheable_source
        && core_program_within_node_budget(&program, COMPILED_PROGRAM_CACHE_MAX_NODES)
    {
        let cache = COMPILED_PROGRAM_CACHE
            .get_or_init(|| std::sync::Mutex::new(std::collections::VecDeque::new()));
        if let Ok(mut guard) = cache.lock() {
            if let Some(pos) = guard.iter().position(|(cached, _)| cached == source) {
                guard.remove(pos);
            }
            if guard.len() >= COMPILED_PROGRAM_CACHE_CAPACITY {
                guard.pop_front();
            }
            guard.push_back((source.to_owned(), program.clone()));
        }
    }
    Ok(program)
}

/// Parser/emitter roundtrip for source-authoring tools. Unlike
/// `compile_to_legacy_source`, this preserves interface and mate forms instead
/// of returning executable lowered transforms.
pub fn emit_component_interface_source(source: &str) -> CoreResult<String> {
    if !source.contains("(ports") && !source.contains("(place-component") {
        return Ok(source.to_string());
    }
    Parser::parse_without_lowering(source)
        .map_err(|error| compiler_error(CompilerErrorKind::Parse, error))
        .map(|forms| {
            forms
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
        })
}

#[cfg(not(target_arch = "wasm32"))]
fn compile_to_core_program_on_guarded_stack(source: &str) -> CoreResult<CoreProgram> {
    let source = source.to_owned();
    let handle = std::thread::Builder::new()
        .name("ecky-scheme-compile".into())
        .stack_size(ECKY_COMPILE_STACK_SIZE)
        .spawn(move || compile_to_core_program_inner(&source))
        .map_err(|err| {
            CompilerError::new(
                CompilerErrorKind::Internal,
                format!("Failed to start guarded Ecky compiler thread: {err}"),
            )
        })?;

    handle.join().map_err(|_| {
        CompilerError::new(
            CompilerErrorKind::Internal,
            "Ecky compiler panicked while lowering source.",
        )
    })?
}

#[cfg(target_arch = "wasm32")]
fn compile_to_core_program_on_guarded_stack(source: &str) -> CoreResult<CoreProgram> {
    compile_to_core_program_inner(source)
}

fn compile_to_core_program_inner(source: &str) -> CoreResult<CoreProgram> {
    bootstrap::validate_user_source(source)
        .map_err(|err| CompilerError::new(CompilerErrorKind::Parse, err))?;
    validate_surface_form_contracts(source)?;
    if !source_contains_suffixed_unit_literals(source) {
        let legacy_source = rewrite_sequence_destructuring_source(source)?;
        reject_model_level_sequence_forms(&legacy_source)?;
        let legacy_source = lower_component_placement_source(&legacy_source)?;
        let legacy_source = lower_component_definitions_source(&legacy_source)?;

        let mut expanded_error = None;
        if can_use_expanded_ast(&legacy_source) {
            match compile_to_core_program_from_expanded_ast_legacy(&legacy_source) {
                Ok(program) => return verify_compiled_core_program(program, source),
                Err(error) if error.message.contains("analysis-to-geometry cycle") => {
                    return Err(error)
                }
                Err(error) => expanded_error = Some(error),
            }
        }

        return match compile_to_core_program_via_runtime(&legacy_source) {
            Ok(program) => verify_compiled_core_program(program, source),
            Err(runtime_error) => match expanded_error {
                Some(error) if expanded_ast_error_is_authoritative(&error) => Err(error),
                _ => Err(runtime_error),
            },
        };
    }

    let expanded_source = lower_component_placement_source(source)?;
    let expanded_source = lower_component_definitions_source(&expanded_source)?;
    let runtime_source = rewrite_sequence_destructuring_source(source)?;
    reject_model_level_sequence_forms(&runtime_source)?;
    let runtime_source = lower_component_placement_source(&runtime_source)?;
    let runtime_source = lower_component_definitions_source(&runtime_source)?;

    let mut expanded_error = None;
    if can_use_expanded_ast(&expanded_source) {
        match compile_to_core_program_from_expanded_ast(&expanded_source) {
            Ok(program) => return verify_compiled_core_program(program, source),
            Err(error) if error.message.contains("analysis-to-geometry cycle") => {
                return Err(error)
            }
            Err(error) => expanded_error = Some(error),
        }
    }

    match compile_to_core_program_via_runtime(&runtime_source) {
        Ok(program) => verify_compiled_core_program(program, source),
        Err(runtime_error) => match expanded_error {
            Some(error) if expanded_ast_error_is_authoritative(&error) => Err(error),
            _ => Err(runtime_error),
        },
    }
}

fn expanded_ast_error_is_authoritative(error: &CompilerError) -> bool {
    error.kind != CompilerErrorKind::Internal
}

fn validate_surface_form_contracts(source: &str) -> CoreResult<()> {
    let forms = Parser::parse_without_lowering(source)
        .map_err(|err| compiler_error(CompilerErrorKind::Parse, err))?;
    for form in &forms {
        validate_surface_form_contract(form)?;
    }
    Ok(())
}

fn validate_surface_form_contract(expr: &ExprKind) -> CoreResult<()> {
    match expr {
        ExprKind::List(list) => {
            if let Some(head) = list.args.first().and_then(expr_head_name) {
                if matches!(head.as_str(), "for-union" | "for-compound") {
                    validate_for_form_contract(expr, &head, &list.args)?;
                }
            }
            for item in &list.args {
                validate_surface_form_contract(item)?;
            }
        }
        ExprKind::Vector(vector) => {
            for item in &vector.args {
                validate_surface_form_contract(item)?;
            }
        }
        ExprKind::Begin(begin) => {
            for item in &begin.exprs {
                validate_surface_form_contract(item)?;
            }
        }
        ExprKind::Define(definition) => validate_surface_form_contract(&definition.body)?,
        ExprKind::Let(let_expr) => {
            for (_, value) in &let_expr.bindings {
                validate_surface_form_contract(value)?;
            }
            validate_surface_form_contract(&let_expr.body_expr)?;
        }
        ExprKind::LambdaFunction(lambda) => validate_surface_form_contract(&lambda.body)?,
        _ => {}
    }
    Ok(())
}

fn validate_for_form_contract(expr: &ExprKind, head: &str, items: &[ExprKind]) -> CoreResult<()> {
    let binding = items
        .get(1)
        .and_then(|value| expr_list_items(value, "for binding").ok());
    let valid_binding = binding.as_ref().is_some_and(|binding| {
        binding.len() == 2
            && binding.first().and_then(expr_identifier).is_some()
            && binding.first().and_then(expr_identifier).as_deref() != Some("range")
    });
    if items.len() == 3 && valid_binding {
        return Ok(());
    }

    let mut error = CompilerError::new(
        CompilerErrorKind::Parse,
        format!(
            "`{head}` expects `({head} (index count) body)`; `(range count)` plus `lambda` is not this form."
        ),
    )
    .with_help(format!(
        "use `({head} (i 6) body)`; `i` is bound inside body"
    ));
    if let Some(span) = expr_source_span(expr) {
        error = error.with_span(span);
    }
    Err(error)
}

fn source_contains_suffixed_unit_literals(source: &str) -> bool {
    let mut found = false;
    visit_runtime_source_tokens(source, |token| {
        if parse_suffixed_unit_literal(token).is_some() {
            found = true;
        }
    });
    found
}

fn verify_compiled_core_program(mut program: CoreProgram, source: &str) -> CoreResult<CoreProgram> {
    apply_authored_part_root_spans(&mut program, source);
    let literal_dimensions = literal_dimensions_from_program_source(&program, source);
    let _warnings = crate::core_ir::verify_core_program_with_literal_dimensions(
        &program,
        &literal_dimensions,
        program_uses_strict_units(&program),
    )?;
    Ok(program)
}

fn apply_authored_part_root_spans(program: &mut CoreProgram, source: &str) {
    let Ok(forms) = Parser::parse_without_lowering(source) else {
        return;
    };
    let mut spans = BTreeMap::new();
    collect_authored_part_root_spans(&forms, &mut spans);
    for part in &mut program.parts {
        if let Some(span) = spans.get(&part.key).copied() {
            part.root.span = Some(span);
        }
    }
}

fn collect_authored_part_root_spans(forms: &[ExprKind], spans: &mut BTreeMap<String, SourceSpan>) {
    for form in forms {
        collect_authored_model_clause_spans(form, spans);
    }
}

fn collect_authored_model_clause_spans(expr: &ExprKind, spans: &mut BTreeMap<String, SourceSpan>) {
    let Ok(items) = expr_list_items(expr, "model clause") else {
        return;
    };
    let Some(head) = items.first().and_then(expr_head_name) else {
        return;
    };
    match head.as_str() {
        "model" | "begin" => {
            for item in items.iter().skip(1) {
                collect_authored_model_clause_spans(item, spans);
            }
        }
        "let" | "let*" if items.len() >= 3 => {
            for item in items.iter().skip(2) {
                collect_authored_model_clause_spans(item, spans);
            }
        }
        "part" => {
            let Some(key) = items.get(1).and_then(expr_identifier) else {
                return;
            };
            let body = if items.len() >= 4
                && matches!(&items[2], ExprKind::Atom(Atom { syn }) if matches!(syn.ty, TokenType::StringLiteral(_) | TokenType::Identifier(_) | TokenType::Keyword(_)))
            {
                items.get(3)
            } else {
                items.get(2)
            };
            if let Some(span) = body.and_then(expr_source_span) {
                spans.insert(key, span);
            }
        }
        "feature" => {
            let Some(key) = items.get(1).and_then(expr_identifier) else {
                return;
            };
            if let Some(span) = items.last().and_then(expr_source_span) {
                spans.insert(key, span);
            }
        }
        _ => {}
    }
}

fn literal_dimensions_from_program_source(
    program: &CoreProgram,
    source: &str,
) -> HashMap<SourceSpan, String> {
    let mut literal_dimensions = HashMap::new();
    for part in &program.parts {
        collect_literal_dimensions_from_node(&part.root, source, &mut literal_dimensions);
    }
    literal_dimensions
}

fn collect_literal_dimensions_from_node(
    node: &CoreNode,
    source: &str,
    literal_dimensions: &mut HashMap<SourceSpan, String>,
) {
    if let CoreNodeKind::Literal(CoreLiteral::Number(_)) = &node.kind {
        if let Some(span) = node.span {
            let start = span.start as usize;
            let end = span.end as usize;
            if start < end
                && end <= source.len()
                && source.is_char_boundary(start)
                && source.is_char_boundary(end)
            {
                if let Some((_, dimension)) = parse_suffixed_unit_literal(&source[start..end]) {
                    literal_dimensions.insert(span, dimension.to_string());
                }
            }
        }
    }

    match &node.kind {
        CoreNodeKind::Literal(_) | CoreNodeKind::Reference(_) => {}
        CoreNodeKind::Build { bindings, result } => {
            for binding in bindings {
                collect_literal_dimensions_from_node(&binding.value, source, literal_dimensions);
            }
            collect_literal_dimensions_from_node(result, source, literal_dimensions);
        }
        CoreNodeKind::Let { bindings, body } => {
            for binding in bindings {
                collect_literal_dimensions_from_node(&binding.value, source, literal_dimensions);
            }
            collect_literal_dimensions_from_node(body, source, literal_dimensions);
        }
        CoreNodeKind::If {
            condition,
            then_branch,
            else_branch,
        } => {
            collect_literal_dimensions_from_node(condition, source, literal_dimensions);
            collect_literal_dimensions_from_node(then_branch, source, literal_dimensions);
            collect_literal_dimensions_from_node(else_branch, source, literal_dimensions);
        }
        CoreNodeKind::Call { args, keywords, .. } => {
            for arg in args {
                collect_literal_dimensions_from_node(arg, source, literal_dimensions);
            }
            for keyword in keywords {
                collect_literal_dimensions_from_node(
                    keyword.source_node(),
                    source,
                    literal_dimensions,
                );
            }
        }
        CoreNodeKind::Range { start, end } => {
            collect_literal_dimensions_from_node(start, source, literal_dimensions);
            collect_literal_dimensions_from_node(end, source, literal_dimensions);
        }
        CoreNodeKind::Map { sources, body, .. } => {
            for item in sources {
                collect_literal_dimensions_from_node(item, source, literal_dimensions);
            }
            collect_literal_dimensions_from_node(body, source, literal_dimensions);
        }
        CoreNodeKind::Apply { args, list, .. } => {
            for arg in args {
                collect_literal_dimensions_from_node(arg, source, literal_dimensions);
            }
            collect_literal_dimensions_from_node(list, source, literal_dimensions);
        }
        CoreNodeKind::List(items) | CoreNodeKind::Group(items) => {
            for item in items {
                collect_literal_dimensions_from_node(item, source, literal_dimensions);
            }
        }
    }
}

fn program_uses_strict_units(program: &CoreProgram) -> bool {
    matches!(
        program.metadata.get("units").or_else(|| program.metadata.get(":units")),
        Some(CoreMetadataValue::Symbol(value) | CoreMetadataValue::Text(value)) if value == "strict"
    )
}

fn validate_source_budget_before_steel(source: &str) -> CoreResult<()> {
    if source.len() > ECKY_SOURCE_MAX_BYTES {
        return Err(source_budget_error(format!(
            "Ecky source is too large before Steel lowering: {} bytes exceeds limit {} bytes.",
            source.len(),
            ECKY_SOURCE_MAX_BYTES
        )));
    }

    let mut depth = 0usize;
    let mut list_forms = 0usize;
    let mut in_string = false;
    let mut string_start: Option<usize> = None;
    let mut escaped = false;
    let mut in_comment = false;
    let mut open_paren_offsets: Vec<usize> = Vec::new();

    for (offset, ch) in source.char_indices() {
        if in_comment {
            if ch == '\n' {
                in_comment = false;
            }
            continue;
        }

        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
                string_start = None;
            }
            continue;
        }

        match ch {
            ';' => in_comment = true,
            '"' => {
                in_string = true;
                string_start = Some(offset);
            }
            '(' => {
                depth += 1;
                list_forms += 1;
                open_paren_offsets.push(offset);
                if depth > ECKY_SOURCE_MAX_PAREN_DEPTH {
                    return Err(source_budget_error(format!(
                        "Ecky source nesting depth is too high before Steel lowering: depth {} at byte {} exceeds limit {}.",
                        depth, offset, ECKY_SOURCE_MAX_PAREN_DEPTH
                    )));
                }
                if list_forms > ECKY_SOURCE_MAX_LIST_FORMS {
                    return Err(source_budget_error(format!(
                        "Ecky source has too many list forms before Steel lowering: {} exceeds limit {}.",
                        list_forms, ECKY_SOURCE_MAX_LIST_FORMS
                    )));
                }
            }
            ')' => {
                if depth == 0 {
                    return Err(CompilerError::new(
                        CompilerErrorKind::Parse,
                        format!(
                            "Unexpected `)` at byte {offset} (line {}).",
                            byte_to_line(source, offset)
                        ),
                    )
                    .with_span(SourceSpan::new(
                        None,
                        offset as u32,
                        offset.saturating_add(ch.len_utf8()) as u32,
                    )));
                }
                depth -= 1;
                open_paren_offsets.pop();
            }
            _ => {}
        }
    }

    if in_string {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            "Unterminated string literal in Ecky source.",
        )
        .with_span(SourceSpan::new(
            None,
            string_start.unwrap_or(source.len()) as u32,
            source.len() as u32,
        )));
    }

    if depth != 0 {
        let last_open = open_paren_offsets.last().copied().unwrap_or(0);
        let line = byte_to_line(source, last_open);
        let context = source_line_at(source, last_open);
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            format!(
                "Unclosed `(` in Ecky source. {depth} unmatched opening paren(s). Last unclosed `(` at line {line}: {context}",
            ),
        )
        .with_span(SourceSpan::new(
            None,
            last_open as u32,
            last_open.saturating_add('('.len_utf8()) as u32,
        )));
    }

    let forms = Parser::parse_without_lowering(source)
        .map_err(|err| compiler_error(CompilerErrorKind::Parse, err))?;
    validate_mesh_sequence_budgets(&forms)?;

    Ok(())
}

fn validate_mesh_sequence_budgets(forms: &[ExprKind]) -> CoreResult<()> {
    for form in forms {
        validate_mesh_sequence_budget_expr(form)?;
    }
    Ok(())
}

fn validate_mesh_sequence_budget_expr(expr: &ExprKind) -> CoreResult<()> {
    match expr {
        ExprKind::List(list) => {
            let head = list.args.first().and_then(expr_head_name);
            if head
                .as_deref()
                .is_some_and(|name| matches!(name, "mesh" | "polyhedron"))
            {
                let operation = head.expect("checked above");
                let mut index = 1usize;
                while index + 1 < list.args.len() {
                    if let Some(keyword) = instantiation_keyword_name(&list.args[index]) {
                        let limit = match keyword.as_str() {
                            "vertices" => MAX_MESH_LITERAL_VERTICES,
                            "triangles" => MAX_MESH_LITERAL_TRIANGLES,
                            _ => {
                                index += 2;
                                continue;
                            }
                        };
                        if let Some(observed) = static_mesh_sequence_length(&list.args[index + 1]) {
                            if observed > limit {
                                return Err(source_budget_error(format!(
                                    "`{operation}` {keyword} count {observed} exceeds allowed count {limit} before Steel lowering."
                                )));
                            }
                        }
                        index += 2;
                        continue;
                    }
                    index += 1;
                }
            }
            for item in &list.args {
                validate_mesh_sequence_budget_expr(item)?;
            }
        }
        ExprKind::Begin(begin) => validate_mesh_sequence_budgets(&begin.exprs)?,
        ExprKind::Define(definition) => validate_mesh_sequence_budget_expr(&definition.body)?,
        _ => {}
    }
    Ok(())
}

fn static_mesh_sequence_length(expr: &ExprKind) -> Option<usize> {
    let items = expr_list_items(expr, "mesh sequence").ok()?;
    let head = items.first().and_then(expr_head_name);
    match head.as_deref() {
        Some("map") if items.len() >= 3 => static_mesh_sequence_length(&items[2]),
        Some("reverse") if items.len() == 2 => static_mesh_sequence_length(&items[1]),
        Some("append") => items
            .iter()
            .skip(1)
            .map(static_mesh_sequence_length)
            .try_fold(0usize, |total, count| total.checked_add(count?)),
        Some("range") if items.len() == 3 => {
            let start = parse_integer_literal(&items[1], "mesh range start").ok()?;
            let end = parse_integer_literal(&items[2], "mesh range end").ok()?;
            usize::try_from((end - start).max(0)).ok()
        }
        Some("list") => Some(items.len().saturating_sub(1)),
        Some(_) => None,
        None => Some(items.len()),
    }
}

fn byte_to_line(source: &str, byte_offset: usize) -> usize {
    source[..byte_offset.min(source.len())]
        .chars()
        .filter(|&c| c == '\n')
        .count()
        + 1
}

fn source_line_at(source: &str, byte_offset: usize) -> String {
    let start = source[..byte_offset.min(source.len())]
        .rfind('\n')
        .map_or(0, |p| p + 1);
    let end = source[byte_offset.min(source.len())..]
        .find('\n')
        .map_or(source.len(), |p| byte_offset + p);
    source[start..end].trim().to_string()
}

fn source_budget_error(message: String) -> CompilerError {
    CompilerError::new(CompilerErrorKind::UnsupportedFeature, message).with_help(
        "Reduce generated repetition, use `range`/`map`/`repeat-*` helpers, or split the model into smaller parts before rendering.",
    )
}

fn can_use_expanded_ast(source: &str) -> bool {
    !source.contains("(define-syntax ") && !source.contains("(set! ")
}

fn compile_to_core_program_via_runtime(source: &str) -> CoreResult<CoreProgram> {
    let mut engine = bootstrap::new_engine();
    let runtime_source = rewrite_runtime_model_clause_wrappers(source)?;
    seed_symbol_bindings(&mut engine, &runtime_source);
    let wrapped = bootstrap::wrap_user_source(&runtime_source);
    let values = engine
        .compile_and_run_raw_program(wrapped)
        .map_err(|err| compiler_error(CompilerErrorKind::Parse, err))?;

    let root = if let Some(last) = values.last().cloned() {
        if matches!(last, SteelVal::Void) {
            engine
                .extract_value("model-root")
                .map_err(|err| compiler_error(CompilerErrorKind::Resolve, err))?
        } else {
            last
        }
    } else {
        engine
            .extract_value("model-root")
            .map_err(|err| compiler_error(CompilerErrorKind::Resolve, err))?
    };

    parse_program(&root)
}

fn parse_suffixed_unit_literal(token: &str) -> Option<(f64, &'static str)> {
    for (suffix, multiplier, dimension) in [
        ("deg", 1.0, "angle"),
        ("rad", 180.0 / std::f64::consts::PI, "angle"),
        ("mm", 1.0, "length"),
        ("cm", 10.0, "length"),
        ("in", 25.4, "length"),
        ("m", 1000.0, "length"),
    ] {
        let Some(number) = token.strip_suffix(suffix) else {
            continue;
        };
        if number.is_empty() || number == "+" || number == "-" {
            return None;
        }
        let Ok(parsed) = number.parse::<f64>() else {
            return None;
        };
        return Some((parsed * multiplier, dimension));
    }
    None
}

fn parse_numeric_text_with_optional_unit(token: &str) -> Option<(f64, Option<&'static str>)> {
    if let Some((value, dimension)) = parse_suffixed_unit_literal(token) {
        return Some((value, Some(dimension)));
    }
    token.parse::<f64>().ok().map(|value| (value, None))
}

fn rewrite_runtime_model_clause_wrappers(source: &str) -> CoreResult<String> {
    let forms = Parser::parse_without_lowering(source)
        .map_err(|err| compiler_error(CompilerErrorKind::Parse, err))?;
    Ok(forms
        .iter()
        .map(rewrite_runtime_expr_source)
        .collect::<Vec<_>>()
        .join("\n"))
}

fn rewrite_runtime_expr_source(expr: &ExprKind) -> String {
    match expr {
        ExprKind::List(list) => {
            if expr_list_head_is(&list.args, "define-syntax") {
                return expr.to_string();
            }
            if expr_list_head_is(&list.args, "analysis") {
                return "analysis".to_string();
            }
            if let Some(rewritten_repeat) = rewrite_runtime_repeat_call_source(&list.args) {
                return rewritten_repeat;
            }
            if expr_list_head_is(&list.args, "model") {
                return rewrite_runtime_model_source(&list.args);
            }
            format!(
                "({})",
                list.args
                    .iter()
                    .map(rewrite_runtime_expr_source)
                    .collect::<Vec<_>>()
                    .join(" ")
            )
        }
        ExprKind::Define(_) => expr.to_string(),
        ExprKind::Begin(begin) => format!(
            "(begin {})",
            begin
                .exprs
                .iter()
                .map(rewrite_runtime_expr_source)
                .collect::<Vec<_>>()
                .join(" ")
        ),
        _ => expr.to_string(),
    }
}

fn rewrite_runtime_repeat_body_source(
    expr: &ExprKind,
    preserved_locals: &BTreeSet<String>,
) -> String {
    if !expr_references_preserved_locals(expr, preserved_locals) {
        return rewrite_runtime_expr_source(expr);
    }

    match expr {
        ExprKind::List(list) => format!(
            "(list {})",
            list.args
                .iter()
                .enumerate()
                .map(|(index, item)| {
                    rewrite_runtime_repeat_item_source(item, preserved_locals, index == 0)
                })
                .collect::<Vec<_>>()
                .join(" ")
        ),
        _ => rewrite_runtime_repeat_item_source(expr, preserved_locals, false),
    }
}

fn rewrite_runtime_repeat_item_source(
    expr: &ExprKind,
    preserved_locals: &BTreeSet<String>,
    head_position: bool,
) -> String {
    match expr {
        ExprKind::Atom(atom) => match &atom.syn.ty {
            TokenType::Identifier(name) => {
                let name = name.to_string();
                if head_position || preserved_locals.contains(&name) {
                    format!("(quote {name})")
                } else {
                    expr.to_string()
                }
            }
            _ => expr.to_string(),
        },
        ExprKind::List(_) => rewrite_runtime_repeat_body_source(expr, preserved_locals),
        _ => rewrite_runtime_expr_source(expr),
    }
}

fn expr_references_preserved_locals(expr: &ExprKind, preserved_locals: &BTreeSet<String>) -> bool {
    match expr {
        ExprKind::Atom(atom) => match &atom.syn.ty {
            TokenType::Identifier(name) => preserved_locals.contains(&name.to_string()),
            _ => false,
        },
        ExprKind::List(list) => list
            .args
            .iter()
            .any(|item| expr_references_preserved_locals(item, preserved_locals)),
        ExprKind::Begin(begin) => begin
            .exprs
            .iter()
            .any(|item| expr_references_preserved_locals(item, preserved_locals)),
        ExprKind::Define(def) => expr_references_preserved_locals(&def.body, preserved_locals),
        _ => false,
    }
}

fn rewrite_runtime_model_source(items: &[ExprKind]) -> String {
    let groups = items
        .iter()
        .skip(1)
        .map(rewrite_runtime_model_clause_group_source)
        .collect::<Vec<_>>();
    format!("(cons 'model {})", append_runtime_clause_groups(groups))
}

fn rewrite_runtime_model_clause_group_source(expr: &ExprKind) -> String {
    let Ok(items) = expr_list_items(expr, "model clause") else {
        return format!("(list {})", expr);
    };
    let Some(head) = items.first().and_then(expr_head_name) else {
        return format!("(list {})", expr);
    };

    match head.as_str() {
        "verify" | "meta" => format!("(list (quote {}))", expr),
        "begin" => append_runtime_clause_groups(
            items
                .iter()
                .skip(1)
                .map(rewrite_runtime_model_clause_group_source)
                .collect(),
        ),
        "let" | "let*" if items.len() >= 3 => {
            let body = append_runtime_clause_groups(
                items
                    .iter()
                    .skip(2)
                    .map(rewrite_runtime_model_clause_group_source)
                    .collect(),
            );
            format!("({} {} {})", head, items[1], body)
        }
        "analysis" => format!("(list (quote {}))", rewrite_runtime_expr_source(expr)),
        _ => format!("(list {})", rewrite_runtime_expr_source(expr)),
    }
}

fn rewrite_runtime_repeat_call_source(items: &[ExprKind]) -> Option<String> {
    let head = items.first().and_then(expr_head_name)?;
    if !matches!(
        head.as_str(),
        "repeat" | "repeat-union" | "repeat-compound" | "repeat-pick"
    ) {
        return None;
    }
    let index_symbol = items.get(1).and_then(expr_identifier)?;
    let mut preserved_locals = BTreeSet::new();
    preserved_locals.insert(index_symbol.clone());

    match head.as_str() {
        "repeat" | "repeat-union" | "repeat-compound" if items.len() == 4 => Some(format!(
            "(list (quote {head}) (quote {index_symbol}) {} {})",
            rewrite_runtime_expr_source(&items[2]),
            rewrite_runtime_repeat_body_source(&items[3], &preserved_locals),
        )),
        "repeat-pick" if items.len() == 5 => Some(format!(
            "(list (quote {head}) (quote {index_symbol}) {} {} {})",
            rewrite_runtime_expr_source(&items[2]),
            rewrite_runtime_repeat_body_source(&items[3], &preserved_locals),
            rewrite_runtime_repeat_body_source(&items[4], &preserved_locals),
        )),
        _ => None,
    }
}

fn append_runtime_clause_groups(groups: Vec<String>) -> String {
    match groups.len() {
        0 => "'()".to_string(),
        1 => groups[0].clone(),
        _ => format!("(append {})", groups.join(" ")),
    }
}

fn reject_model_level_sequence_forms(source: &str) -> CoreResult<()> {
    let forms = Parser::parse_without_lowering(source)
        .map_err(|err| compiler_error(CompilerErrorKind::Parse, err))?;
    for form in &forms {
        reject_model_level_sequence_forms_in_top_level(form)?;
    }
    Ok(())
}

fn reject_model_level_sequence_forms_in_top_level(form: &ExprKind) -> CoreResult<()> {
    match form {
        ExprKind::Begin(begin) => {
            for item in &begin.exprs {
                reject_model_level_sequence_forms_in_top_level(item)?;
            }
        }
        ExprKind::List(list) if expr_list_head_is(&list.args, "model") => {
            reject_model_level_sequence_forms_in_model(&list.args[1..])?;
        }
        _ => {}
    }
    Ok(())
}

fn reject_model_level_sequence_forms_in_model(forms: &[ExprKind]) -> CoreResult<()> {
    for form in forms {
        reject_model_level_sequence_form_group(form)?;
    }
    Ok(())
}

fn reject_model_level_sequence_form_group(form: &ExprKind) -> CoreResult<()> {
    match form {
        ExprKind::Begin(begin) => {
            for item in &begin.exprs {
                reject_model_level_sequence_form_group(item)?;
            }
        }
        ExprKind::Let(let_expr) => {
            reject_model_level_sequence_form_group(&let_expr.body_expr)?;
        }
        ExprKind::List(_) | ExprKind::Vector(_) => {
            let items = expr_list_items(form, "model clause")?;
            if let Some(head) = items.first().and_then(expr_head_name) {
                match head.as_str() {
                    "begin" => {
                        for item in items.iter().skip(1) {
                            reject_model_level_sequence_form_group(item)?;
                        }
                    }
                    "let" | "let*" if items.len() >= 3 => {
                        for item in items.iter().skip(2) {
                            reject_model_level_sequence_form_group(item)?;
                        }
                    }
                    "map" | "range" => return Err(model_level_sequence_form_error(head.as_str())),
                    "define" => return Err(define_inside_model_error()),
                    _ => {}
                }
            }
        }
        _ => {}
    }
    Ok(())
}

fn model_level_sequence_form_error(name: &str) -> CompilerError {
    CompilerError::new(
        CompilerErrorKind::UnsupportedFeature,
        format!(
            "Model children are clauses, not sequence expressions. Supported direct clauses: `params`, `verify`, `part`, `feature`, `meta`. Supported wrappers: `begin`, `let`, `let*`. `{}` belongs inside `(part ...)` geometry/list expressions.",
            name
        ),
    )
}

fn define_inside_model_error() -> CompilerError {
    CompilerError::new(
        CompilerErrorKind::UnsupportedFeature,
        "`(define ...)` is not supported inside `(model ...)`. \
         Top-level `(define (fn args) ...)` helper functions are allowed outside \
         `(model ...)`, but computed values that reference params must use `let*` \
         inside each `(part ...)`. For example: \
         `(part body (let* ((half (/ frame_length 2))) (box half 10 10)))`.",
    )
}

fn compile_to_core_program_from_expanded_ast(source: &str) -> CoreResult<CoreProgram> {
    validate_source_budget_before_steel(source)?;
    // Mirror the legacy expanded path: static zip/enumerate tuple
    // destructuring in `map` lambdas is rewritten before Steel expansion.
    let source = rewrite_sequence_destructuring_source(source)?;
    let mut engine = bootstrap::new_engine();
    let (wrapped, offset_map) = wrap_expanded_ast_source(&source);
    let forms = engine
        .emit_expanded_ast_without_optimizations(&wrapped, None)
        .map_err(|err| compiler_error(CompilerErrorKind::Parse, err))?;
    let decoded = forms
        .iter()
        .map(decode_expanded_expr)
        .map(|expr| remap_expanded_source_spans(expr, &offset_map))
        .collect::<Vec<_>>();
    parse_expanded_program(&decoded)
}

fn compile_to_core_program_from_expanded_ast_legacy(source: &str) -> CoreResult<CoreProgram> {
    validate_source_budget_before_steel(source)?;
    let source = rewrite_sequence_destructuring_source(source)?;
    let source = lower_component_definitions_source(&source)?;
    let mut engine = bootstrap::new_engine();
    let wrapped = wrap_expanded_ast_source_legacy(&source);
    let forms = engine
        .emit_expanded_ast_without_optimizations(&wrapped, None)
        .map_err(|err| compiler_error(CompilerErrorKind::Parse, err))?;
    let decoded = forms.iter().map(decode_expanded_expr).collect::<Vec<_>>();
    parse_expanded_program(&decoded)
}

fn rewrite_sequence_destructuring_source(source: &str) -> CoreResult<String> {
    if !source.contains("(lambda ((") {
        return Ok(source.to_string());
    }
    let forms = Parser::parse_without_lowering(source)
        .map_err(|err| compiler_error(CompilerErrorKind::Parse, err))?;
    forms
        .iter()
        .map(rewrite_sequence_destructuring_expr)
        .collect::<CoreResult<Vec<_>>>()
        .map(|forms| forms.join("\n"))
}

fn rewrite_sequence_destructuring_expr(expr: &ExprKind) -> CoreResult<String> {
    match expr {
        ExprKind::List(list) => {
            if expr_list_head_is(&list.args, "map") && list.args.len() == 3 {
                if let Some((names, body_source)) = sequence_destructuring_lambda(&list.args[1])? {
                    return rewrite_map_destructuring(&names, &body_source, &list.args[2]);
                }
            }
            let rendered = list
                .args
                .iter()
                .map(rewrite_sequence_destructuring_expr)
                .collect::<CoreResult<Vec<_>>>()?;
            Ok(format!("({})", rendered.join(" ")))
        }
        ExprKind::LambdaFunction(_) => {
            if sequence_destructuring_lambda(expr)?.is_some() {
                return Err(sequence_callable_kind_error(
                    "`map` lambda parameter",
                    "symbol outside supported static destructuring",
                    "destructuring",
                    expr_source_span(expr),
                ));
            }
            Ok(expr.to_string())
        }
        _ => Ok(expr.to_string()),
    }
}

fn sequence_destructuring_lambda(expr: &ExprKind) -> CoreResult<Option<(Vec<String>, String)>> {
    let (pattern, body_source) = match expr {
        ExprKind::LambdaFunction(lambda) => {
            if lambda.args.len() != 1 {
                return Ok(None);
            }
            (
                lambda.args[0].clone(),
                rewrite_sequence_destructuring_expr(&lambda.body)?,
            )
        }
        ExprKind::List(list) => {
            if !expr_list_head_is(&list.args, "lambda") || list.args.len() < 3 {
                return Ok(None);
            }
            let params =
                expr_list_items(&list.args[1], "`map` lambda destructuring parameter list")?;
            if params.len() != 1 {
                return Ok(None);
            }
            let body_parts = list.args[2..]
                .iter()
                .map(rewrite_sequence_destructuring_expr)
                .collect::<CoreResult<Vec<_>>>()?;
            let body_source = if body_parts.len() == 1 {
                body_parts[0].clone()
            } else {
                format!("(begin {})", body_parts.join(" "))
            };
            (params[0].clone(), body_source)
        }
        _ => return Ok(None),
    };
    let Ok(pattern_items) = expr_list_items(&pattern, "`map` lambda destructuring parameter")
    else {
        return Ok(None);
    };
    let names = pattern_items
        .iter()
        .map(|item| {
            expr_identifier(item).ok_or_else(|| {
                sequence_callable_kind_error(
                    "`map` lambda parameter",
                    "symbol in destructuring pattern",
                    &expr_actual_kind_label(item),
                    expr_source_span(item),
                )
            })
        })
        .collect::<CoreResult<Vec<_>>>()?;
    if names.is_empty() {
        return Err(sequence_callable_arity_error(
            "`map` lambda parameter",
            1,
            0,
            expr_source_span(&pattern),
        ));
    }
    Ok(Some((names, body_source)))
}

fn rewrite_map_destructuring(
    names: &[String],
    body_source: &str,
    source: &ExprKind,
) -> CoreResult<String> {
    if matches!(source, ExprKind::Quote(_)) {
        return Err(CompilerError::new(
            CompilerErrorKind::UnsupportedFeature,
            "`map` tuple destructuring does not accept quoted tuple data; use `zip` or static `enumerate` as the source.",
        )
        .with_help(
            "For paired sequences, write `(map (lambda ((x y)) ...) (zip xs ys))`. For a static indexed sequence, use `(enumerate values)`.",
        )
        .with_span(expr_source_span(source).unwrap_or(SourceSpan::new(None, 0, 0))));
    }
    let source_items = expr_list_items(source, "`map` destructuring source")?;
    let source_head = source_items
        .first()
        .and_then(expr_identifier)
        .map(|name| normalize_hygienic_op_name(&name))
        .unwrap_or_default();
    let params = names.join(" ");
    match source_head.as_str() {
        "zip" => {
            if source_items.len() - 1 != names.len() {
                return Err(sequence_callable_arity_error(
                    "`map` lambda parameter",
                    source_items.len() - 1,
                    names.len(),
                    expr_source_span(source),
                ));
            }
            let sources = source_items[1..]
                .iter()
                .map(rewrite_sequence_destructuring_expr)
                .collect::<CoreResult<Vec<_>>>()?;
            Ok(format!(
                "(map (lambda ({params}) {body_source}) {})",
                sources.join(" ")
            ))
        }
        "enumerate" => {
            if names.len() != 2 {
                return Err(sequence_callable_arity_error(
                    "`map` lambda parameter",
                    2,
                    names.len(),
                    expr_source_span(source),
                ));
            }
            if source_items.len() != 2 {
                return Err(sequence_arity_error(
                    "`enumerate`",
                    "one list",
                    source_items.len().saturating_sub(1),
                    expr_source_span(source),
                ));
            }
            let count = static_sequence_length(&source_items[1]).ok_or_else(|| {
                sequence_callable_kind_error(
                    "`map` lambda parameter",
                    "static `enumerate` source for destructuring",
                    "dynamic destructuring",
                    expr_source_span(source),
                )
            })?;
            let source = rewrite_sequence_destructuring_expr(&source_items[1])?;
            Ok(format!(
                "(map (lambda ({params}) {body_source}) (range 0 {count}) {source})"
            ))
        }
        _ => Err(sequence_callable_kind_error(
            "`map` lambda parameter",
            "`zip` or static `enumerate` source for destructuring",
            "destructuring",
            expr_source_span(source),
        )),
    }
}

fn static_sequence_length(expr: &ExprKind) -> Option<i64> {
    let items = expr_list_items(expr, "static sequence").ok()?;
    let head = items
        .first()
        .and_then(expr_identifier)
        .map(|name| normalize_hygienic_op_name(&name))?;
    match head.as_str() {
        "list" => Some(items.len().saturating_sub(1) as i64),
        "range" if items.len() == 3 => {
            let start = parse_integer_literal(&items[1], "range start").ok()?;
            let end = parse_integer_literal(&items[2], "range end").ok()?;
            Some((end - start).max(0))
        }
        _ => None,
    }
}

const COMPONENT_MAX_NESTING_DEPTH: usize = 32;

#[derive(Clone, Debug)]
struct ComponentSignatureEntry {
    key: String,
    default_source: Option<String>,
}

#[derive(Clone, Debug)]
struct ComponentDefinition {
    name: String,
    entries: Vec<ComponentSignatureEntry>,
    ports: Vec<ComponentPortTemplate>,
    body: ExprKind,
    verify_clauses: Vec<ExprKind>,
}

#[derive(Clone, Debug)]
struct ComponentPortTemplate {
    port_id: String,
    type_id: String,
    compatible_with: Vec<String>,
    params: BTreeMap<String, ExprKind>,
    frame: ComponentFrameTemplate,
}

#[derive(Clone, Debug)]
struct ComponentFrameTemplate {
    origin: [ExprKind; 3],
    x_axis: [ExprKind; 3],
    z_axis: [ExprKind; 3],
}

/// Lowers source-native component ports and mates to existing `plane`/`place`
/// geometry before ordinary component expansion. Sources without placement
/// forms pass through byte-identical.
fn lower_component_placement_source(source: &str) -> CoreResult<String> {
    if !source.contains("(ports") && !source.contains("(place-component") {
        return Ok(source.to_string());
    }
    let forms = Parser::parse_without_lowering(source)
        .map_err(|err| compiler_error(CompilerErrorKind::Parse, err))?;
    let mut definitions = Vec::new();
    for form in &forms {
        collect_component_definitions(form, &mut definitions)?;
    }
    let registry = definitions
        .into_iter()
        .map(|definition| (definition.name.clone(), definition))
        .collect::<BTreeMap<_, _>>();
    let top_level_bindings = collect_top_level_define_names(&forms);
    for definition in registry.values() {
        check_component_closedness(definition, &registry, &top_level_bindings)?;
    }
    let part_ports = collect_output_part_ports(&forms)?;
    let rendered = forms
        .iter()
        .map(|form| rewrite_component_placement_form(form, &registry, &part_ports))
        .collect::<CoreResult<Vec<_>>>()?;
    Ok(rendered.join("\n"))
}

/// Resolves authored mate intent beside Core geometry. Runtime manifests use
/// this sidecar; backends still receive only ordinary mirror/place nodes.
pub fn inspect_component_placement_evidence(
    source: &str,
    numeric_parameters: &BTreeMap<String, f64>,
) -> CoreResult<Vec<AuthoredPlacementEvidence>> {
    if !source.contains("(place-component") {
        return Ok(Vec::new());
    }
    let forms = Parser::parse_without_lowering(source)
        .map_err(|error| compiler_error(CompilerErrorKind::Parse, error))?;
    let mut definitions = Vec::new();
    for form in &forms {
        collect_component_definitions(form, &mut definitions)?;
    }
    let registry = definitions
        .into_iter()
        .map(|definition| (definition.name.clone(), definition))
        .collect::<BTreeMap<_, _>>();
    let part_ports = collect_output_part_ports(&forms)?;
    let mut evidence = Vec::new();
    for form in &forms {
        collect_authored_placement_evidence(
            form,
            None,
            &registry,
            &part_ports,
            numeric_parameters,
            &mut evidence,
        )?;
    }
    Ok(evidence)
}

fn collect_authored_placement_evidence(
    expr: &ExprKind,
    current_instance: Option<&str>,
    registry: &BTreeMap<String, ComponentDefinition>,
    part_ports: &BTreeMap<String, BTreeMap<String, ComponentPortTemplate>>,
    numeric_parameters: &BTreeMap<String, f64>,
    evidence: &mut Vec<AuthoredPlacementEvidence>,
) -> CoreResult<()> {
    let Ok(items) = expr_list_items(expr, "placement evidence") else {
        return Ok(());
    };
    let head = items.first().and_then(expr_identifier);
    if matches!(head.as_deref(), Some("part") | Some("feature")) {
        let instance_id = items.get(1).and_then(expr_identifier).ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Resolve,
                "Placed output part requires a literal stable id.",
            )
        })?;
        for item in items.iter().skip(2).filter(|item| !is_ports_clause(item)) {
            collect_authored_placement_evidence(
                item,
                Some(&instance_id),
                registry,
                part_ports,
                numeric_parameters,
                evidence,
            )?;
        }
        return Ok(());
    }
    if head.as_deref() == Some("place-component") {
        let instance_id = current_instance.ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Resolve,
                "`place-component` must belong to a named output part for durable evidence.",
            )
        })?;
        evidence.push(resolve_authored_placement_evidence(
            expr,
            &items,
            instance_id,
            registry,
            part_ports,
            numeric_parameters,
        )?);
        return Ok(());
    }
    if head.as_deref() == Some("quote") {
        return Ok(());
    }
    for item in items.iter().skip(1) {
        collect_authored_placement_evidence(
            item,
            current_instance,
            registry,
            part_ports,
            numeric_parameters,
            evidence,
        )?;
    }
    Ok(())
}

fn resolve_authored_placement_evidence(
    authored_expr: &ExprKind,
    items: &[ExprKind],
    instance_id: &str,
    registry: &BTreeMap<String, ComponentDefinition>,
    part_ports: &BTreeMap<String, BTreeMap<String, ComponentPortTemplate>>,
    numeric_parameters: &BTreeMap<String, f64>,
) -> CoreResult<AuthoredPlacementEvidence> {
    let geometry = items.get(1).ok_or_else(|| {
        CompilerError::new(
            CompilerErrorKind::Parse,
            "`place-component` requires a component invocation.",
        )
    })?;
    let geometry_items = expr_list_items(geometry, "placed component invocation")?;
    let component_id = geometry_items
        .first()
        .and_then(expr_identifier)
        .ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Parse,
                "`place-component` first argument must invoke a named component.",
            )
        })?;
    let component = registry.get(&component_id).ok_or_else(|| {
        CompilerError::new(
            CompilerErrorKind::Resolve,
            format!("`place-component` references unknown component `{component_id}`."),
        )
    })?;
    let mut from = None;
    let mut to = None;
    let mut normal_mode = None;
    let mut roll_degrees = 0.0;
    let mut offset_expr = None;
    let mut mirror_axis = None;
    let mut index = 2usize;
    while index < items.len() {
        let keyword = instantiation_keyword_name(&items[index]).ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Parse,
                "`place-component` options must be keywords.",
            )
        })?;
        let value = items.get(index + 1).ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Parse,
                format!("`place-component` option `:{keyword}` needs a value."),
            )
        })?;
        match keyword.as_str() {
            "from" => from = expr_identifier(value),
            "to" => to = Some(parse_port_reference(value)?),
            "normal" => {
                normal_mode = Some(match expr_identifier(value).as_deref() {
                    Some("aligned") => MateNormalMode::Aligned,
                    Some("opposed") => MateNormalMode::Opposed,
                    _ => {
                        return Err(CompilerError::new(
                            CompilerErrorKind::Resolve,
                            "`place-component :normal` must be `aligned` or `opposed`.",
                        ))
                    }
                })
            }
            "roll" => {
                roll_degrees = evaluate_component_number_with_parameters(
                    value,
                    &BTreeMap::new(),
                    numeric_parameters,
                    &mut BTreeSet::new(),
                    "place-component roll",
                )?
            }
            "offset" => offset_expr = Some(parse_vec3_expressions(value, "mate offset")?),
            "mirror" => {
                mirror_axis = match expr_identifier(value).as_deref() {
                    Some("none") => None,
                    Some("x") => Some(MirrorAxis::X),
                    Some("y") => Some(MirrorAxis::Y),
                    _ => {
                        return Err(CompilerError::new(
                            CompilerErrorKind::Resolve,
                            "`place-component :mirror` must be `none`, `x`, or `y`.",
                        ))
                    }
                }
            }
            other => {
                return Err(CompilerError::new(
                    CompilerErrorKind::UnsupportedFeature,
                    format!("`place-component` does not support `:{other}`."),
                ))
            }
        }
        index += 2;
    }
    let source_port_id = from.ok_or_else(|| {
        CompilerError::new(
            CompilerErrorKind::Parse,
            "`place-component` requires `:from port`.",
        )
    })?;
    let source_port = component
        .ports
        .iter()
        .find(|port| port.port_id == source_port_id)
        .ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Resolve,
                format!("Component `{component_id}` has no port `{source_port_id}`."),
            )
        })?;
    let (target_instance_id, target_port_id) = to.ok_or_else(|| {
        CompilerError::new(
            CompilerErrorKind::Parse,
            "`place-component` requires `:to (port-ref part port)`.",
        )
    })?;
    let target_port = part_ports
        .get(&target_instance_id)
        .and_then(|ports| ports.get(&target_port_id))
        .ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Resolve,
                format!("Target port `{target_instance_id}.{target_port_id}` does not exist."),
            )
        })?;
    let normal_mode = normal_mode.ok_or_else(|| {
        CompilerError::new(
            CompilerErrorKind::Parse,
            "`place-component` requires explicit `:normal aligned|opposed`.",
        )
    })?;
    let component_args =
        resolve_component_argument_sources(component, &geometry_items[1..], registry)?;
    let eval_vec = |values: &[ExprKind; 3], bindings: &BTreeMap<String, String>, label: &str| {
        Ok::<[f64; 3], CompilerError>([
            evaluate_component_number_with_parameters(
                &values[0],
                bindings,
                numeric_parameters,
                &mut BTreeSet::new(),
                label,
            )?,
            evaluate_component_number_with_parameters(
                &values[1],
                bindings,
                numeric_parameters,
                &mut BTreeSet::new(),
                label,
            )?,
            evaluate_component_number_with_parameters(
                &values[2],
                bindings,
                numeric_parameters,
                &mut BTreeSet::new(),
                label,
            )?,
        ])
    };
    let source_origin = eval_vec(&source_port.frame.origin, &component_args, "source origin")?;
    let source_x = eval_vec(&source_port.frame.x_axis, &component_args, "source xAxis")?;
    let source_z = eval_vec(&source_port.frame.z_axis, &component_args, "source zAxis")?;
    let target_origin = eval_vec(&target_port.frame.origin, &BTreeMap::new(), "target origin")?;
    let target_x = eval_vec(&target_port.frame.x_axis, &BTreeMap::new(), "target xAxis")?;
    let target_z = eval_vec(&target_port.frame.z_axis, &BTreeMap::new(), "target zAxis")?;
    let offset = match offset_expr {
        Some(values) => eval_vec(&values, &BTreeMap::new(), "mate offset")?,
        None => [0.0; 3],
    };
    let source_frame = PlacementFrame::from_origin_x_z(
        source_origin,
        source_x,
        source_z,
        &format!("component `{component_id}` port `{source_port_id}`"),
    )
    .map_err(|error| CompilerError::new(CompilerErrorKind::Resolve, error.message))?;
    let target_frame = PlacementFrame::from_origin_x_z(
        target_origin,
        target_x,
        target_z,
        &format!("part `{target_instance_id}` port `{target_port_id}`"),
    )
    .map_err(|error| CompilerError::new(CompilerErrorKind::Resolve, error.message))?;
    let solved = solve_mate(
        &source_frame,
        &target_frame,
        MateModifiers {
            normal_mode,
            roll_degrees,
            offset,
            mirror_axis,
        },
        &format!("mate `{instance_id}`"),
    )
    .map_err(|error| CompilerError::new(CompilerErrorKind::Resolve, error.message))?;
    let mut resolved_fit_values = BTreeMap::new();
    for (key, value) in &source_port.params {
        if let Ok(value) = evaluate_component_number_with_parameters(
            value,
            &component_args,
            numeric_parameters,
            &mut BTreeSet::new(),
            &format!("port fit `{key}`"),
        ) {
            resolved_fit_values.insert(key.clone(), value);
        }
    }
    for (key, value) in &target_port.params {
        if let Ok(value) = evaluate_component_number_with_parameters(
            value,
            &BTreeMap::new(),
            numeric_parameters,
            &mut BTreeSet::new(),
            &format!("target port fit `{key}`"),
        ) {
            let evidence_key = if resolved_fit_values.contains_key(key) {
                format!("target.{key}")
            } else {
                key.clone()
            };
            resolved_fit_values.insert(evidence_key, value);
        }
    }
    let span = expr_source_span(authored_expr);
    Ok(AuthoredPlacementEvidence {
        instance_id: instance_id.to_string(),
        component_id,
        source_instance_id: instance_id.to_string(),
        source_port_id,
        target_instance_id,
        target_port_id,
        placement_frame: solved.placement_frame,
        normal_mode,
        roll_degrees,
        offset,
        mirror_axis,
        resolved_fit_values,
        source_start: span.map(|value| value.start),
        source_end: span.map(|value| value.end),
    })
}

fn collect_output_part_ports(
    forms: &[ExprKind],
) -> CoreResult<BTreeMap<String, BTreeMap<String, ComponentPortTemplate>>> {
    let mut result = BTreeMap::new();
    for form in forms {
        let Ok(items) = expr_list_items(form, "top-level form") else {
            continue;
        };
        if items.first().and_then(expr_head_name).as_deref() != Some("model") {
            continue;
        }
        for clause in items.iter().skip(1) {
            let Ok(part_items) = expr_list_items(clause, "model clause") else {
                continue;
            };
            let head = part_items.first().and_then(expr_head_name);
            if !matches!(head.as_deref(), Some("part") | Some("feature")) {
                continue;
            }
            let Some(part_id) = part_items.get(1).and_then(expr_identifier) else {
                continue;
            };
            let mut ports = BTreeMap::new();
            for item in part_items.iter().skip(2) {
                if !is_ports_clause(item) {
                    continue;
                }
                for port in parse_ports_clause(&part_id, item)? {
                    if ports.insert(port.port_id.clone(), port).is_some() {
                        return Err(CompilerError::new(
                            CompilerErrorKind::Resolve,
                            format!("Part `{part_id}` defines the same port more than once."),
                        ));
                    }
                }
            }
            if !ports.is_empty() && result.insert(part_id.clone(), ports).is_some() {
                return Err(CompilerError::new(
                    CompilerErrorKind::Resolve,
                    format!("Output part `{part_id}` is defined more than once."),
                ));
            }
        }
    }
    Ok(result)
}

fn is_ports_clause(expr: &ExprKind) -> bool {
    expr_list_items(expr, "ports clause")
        .ok()
        .and_then(|items| items.first().and_then(expr_identifier))
        .as_deref()
        == Some("ports")
}

fn parse_ports_clause(owner: &str, expr: &ExprKind) -> CoreResult<Vec<ComponentPortTemplate>> {
    let items = expr_list_items(expr, "ports clause")?;
    let mut ports = Vec::new();
    let mut seen = BTreeSet::new();
    for port_expr in items.iter().skip(1) {
        let port = parse_component_port(owner, port_expr)?;
        if !seen.insert(port.port_id.clone()) {
            return Err(CompilerError::new(
                CompilerErrorKind::Resolve,
                format!(
                    "Component `{owner}` defines port `{}` more than once.",
                    port.port_id
                ),
            ));
        }
        ports.push(port);
    }
    Ok(ports)
}

fn parse_component_port(owner: &str, expr: &ExprKind) -> CoreResult<ComponentPortTemplate> {
    let items = expr_list_items(expr, "port declaration")?;
    if items.first().and_then(expr_identifier).as_deref() != Some("port") || items.len() < 2 {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            format!("Component `{owner}` ports must be `(port id :type ... :frame ...)`."),
        ));
    }
    let port_id = expr_identifier(&items[1]).ok_or_else(|| {
        CompilerError::new(
            CompilerErrorKind::Parse,
            format!("Component `{owner}` port id must be a literal symbol."),
        )
    })?;
    let mut type_id = None;
    let mut compatible_with = Vec::new();
    let mut params = BTreeMap::new();
    let mut frame = None;
    let mut index = 2usize;
    while index < items.len() {
        let keyword = instantiation_keyword_name(&items[index]).ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Parse,
                format!("Component `{owner}` port `{port_id}` expects keyword options."),
            )
        })?;
        let value = items.get(index + 1).ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Parse,
                format!("Component `{owner}` port `{port_id}` option `:{keyword}` needs a value."),
            )
        })?;
        match keyword.as_str() {
            "type" => type_id = Some(expr_value_symbol_or_text(value, "port type")?),
            "compatible-with" => {
                compatible_with = parse_literal_text_list(value, "port compatible-with")?
            }
            "params" => params = parse_port_params(owner, &port_id, value)?,
            "frame" => {
                frame = Some(
                    parse_literal_placement_frame(owner, &port_id, value).map_err(
                        |mut error| {
                            if let Some(span) = expr_source_span(value) {
                                error = error.with_span(span);
                            }
                            error
                        },
                    )?,
                )
            }
            other => {
                return Err(CompilerError::new(
                    CompilerErrorKind::UnsupportedFeature,
                    format!(
                        "Component `{owner}` port `{port_id}` does not support `:{other}` yet."
                    ),
                ))
            }
        }
        index += 2;
    }
    Ok(ComponentPortTemplate {
        port_id,
        type_id: type_id.ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Parse,
                format!("Component `{owner}` port requires `:type`."),
            )
        })?,
        compatible_with,
        params,
        frame: frame.ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Parse,
                format!("Component `{owner}` port requires `:frame`."),
            )
        })?,
    })
}

fn parse_literal_text_list(expr: &ExprKind, context: &str) -> CoreResult<Vec<String>> {
    if let ExprKind::Quote(quote) = expr {
        return parse_literal_text_list(&quote.expr, context);
    }
    let items = expr_list_items(expr, context)?;
    if items.first().and_then(expr_head_name).as_deref() == Some("quote") && items.len() == 2 {
        return parse_literal_text_list(&items[1], context);
    }
    items
        .iter()
        .map(|item| expr_value_symbol_or_text(item, context))
        .collect()
}

fn parse_port_params(
    owner: &str,
    port_id: &str,
    expr: &ExprKind,
) -> CoreResult<BTreeMap<String, ExprKind>> {
    let items = expr_list_items(expr, "port params")?;
    let mut params = BTreeMap::new();
    for item in items {
        let pair = expr_list_items(&item, "port param")?;
        if pair.len() != 2 {
            return Err(CompilerError::new(
                CompilerErrorKind::Parse,
                format!(
                    "Component `{owner}` port `{port_id}` params must be `(name value)` pairs."
                ),
            ));
        }
        let key = expr_identifier(&pair[0]).ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Parse,
                format!("Component `{owner}` port `{port_id}` param name must be a symbol."),
            )
        })?;
        if params.insert(key.clone(), pair[1].clone()).is_some() {
            return Err(CompilerError::new(
                CompilerErrorKind::Resolve,
                format!("Component `{owner}` port `{port_id}` repeats param `{key}`."),
            ));
        }
    }
    Ok(params)
}

fn parse_literal_placement_frame(
    owner: &str,
    port_id: &str,
    expr: &ExprKind,
) -> CoreResult<ComponentFrameTemplate> {
    let items = expr_list_items(expr, "port frame")?;
    if items.first().and_then(expr_identifier).as_deref() != Some("frame") {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            format!("Component `{owner}` port `{port_id}` `:frame` must use `(frame ...)`."),
        ));
    }
    let mut origin = None;
    let mut x_axis = None;
    let mut z_axis = None;
    let mut index = 1usize;
    while index < items.len() {
        let keyword = instantiation_keyword_name(&items[index]).ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Parse,
                format!("Component `{owner}` port `{port_id}` frame expects keyword options."),
            )
        })?;
        let value = items.get(index + 1).ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Parse,
                format!(
                    "Component `{owner}` port `{port_id}` frame option `:{keyword}` needs a value."
                ),
            )
        })?;
        match keyword.as_str() {
            "origin" => origin = Some(parse_vec3_expressions(value, "frame origin")?),
            "x-axis" => x_axis = Some(parse_vec3_expressions(value, "frame xAxis")?),
            "z-axis" => z_axis = Some(parse_vec3_expressions(value, "frame zAxis")?),
            other => {
                return Err(CompilerError::new(
                    CompilerErrorKind::UnsupportedFeature,
                    format!(
                        "Component `{owner}` port `{port_id}` frame does not support `:{other}`."
                    ),
                ))
            }
        }
        index += 2;
    }
    let origin = origin.ok_or_else(|| {
        CompilerError::new(CompilerErrorKind::Parse, "Port frame requires `:origin`.")
    })?;
    let x_axis = x_axis.ok_or_else(|| {
        CompilerError::new(CompilerErrorKind::Parse, "Port frame requires `:x-axis`.")
    })?;
    let z_axis = z_axis.ok_or_else(|| {
        CompilerError::new(CompilerErrorKind::Parse, "Port frame requires `:z-axis`.")
    })?;
    if let (Some(x_axis), Some(z_axis)) = (
        literal_vec3_from_expressions(&x_axis),
        literal_vec3_from_expressions(&z_axis),
    ) {
        PlacementFrame::from_origin_x_z(
            [0.0; 3],
            x_axis,
            z_axis,
            &format!("component `{owner}` port `{port_id}`"),
        )
        .map_err(|error| CompilerError::new(CompilerErrorKind::Resolve, error.message))?;
    }
    Ok(ComponentFrameTemplate {
        origin,
        x_axis,
        z_axis,
    })
}

fn literal_vec3_from_expressions(values: &[ExprKind; 3]) -> Option<[f64; 3]> {
    Some([
        expr_numeric_literal(&values[0])?.0,
        expr_numeric_literal(&values[1])?.0,
        expr_numeric_literal(&values[2])?.0,
    ])
}

fn parse_vec3_expressions(expr: &ExprKind, context: &str) -> CoreResult<[ExprKind; 3]> {
    if let ExprKind::Quote(quote) = expr {
        return parse_vec3_expressions(&quote.expr, context);
    }
    let mut items = expr_list_items(expr, context)?;
    if items.first().and_then(expr_head_name).as_deref() == Some("quote") && items.len() == 2 {
        return parse_vec3_expressions(&items[1], context);
    }
    if items.first().and_then(expr_identifier).as_deref() == Some("list") {
        items.remove(0);
    }
    if items.len() != 3 {
        return Err(CompilerError::new(
            CompilerErrorKind::TypeMismatch,
            format!(
                "{context} requires exactly three coordinate expressions; received {} item(s) from `{expr}`.",
                items.len()
            ),
        ));
    }
    items.try_into().map_err(|_| {
        CompilerError::new(
            CompilerErrorKind::Internal,
            format!("Failed to retain {context} coordinate expressions."),
        )
    })
}

fn rewrite_component_placement_form(
    expr: &ExprKind,
    registry: &BTreeMap<String, ComponentDefinition>,
    part_ports: &BTreeMap<String, BTreeMap<String, ComponentPortTemplate>>,
) -> CoreResult<String> {
    match expr {
        ExprKind::Atom(_) | ExprKind::Quote(_) => Ok(expr.to_string()),
        ExprKind::Define(definition) => Ok(format!(
            "(define {} {})",
            definition.name,
            rewrite_component_placement_form(&definition.body, registry, part_ports)?
        )),
        ExprKind::Begin(begin) => Ok(format!(
            "(begin {})",
            begin
                .exprs
                .iter()
                .map(|item| rewrite_component_placement_form(item, registry, part_ports))
                .collect::<CoreResult<Vec<_>>>()?
                .join(" ")
        )),
        ExprKind::If(if_expr) => Ok(format!(
            "(if {} {} {})",
            rewrite_component_placement_form(&if_expr.test_expr, registry, part_ports)?,
            rewrite_component_placement_form(&if_expr.then_expr, registry, part_ports)?,
            rewrite_component_placement_form(&if_expr.else_expr, registry, part_ports)?
        )),
        ExprKind::Let(let_expr) => {
            let bindings = let_expr
                .bindings
                .iter()
                .map(|(name, value)| {
                    Ok(format!(
                        "({} {})",
                        name,
                        rewrite_component_placement_form(value, registry, part_ports)?
                    ))
                })
                .collect::<CoreResult<Vec<_>>>()?;
            Ok(format!(
                "(let ({}) {})",
                bindings.join(" "),
                rewrite_component_placement_form(&let_expr.body_expr, registry, part_ports)?
            ))
        }
        ExprKind::LambdaFunction(lambda) => Ok(format!(
            "(lambda ({}) {})",
            lambda
                .args
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(" "),
            rewrite_component_placement_form(&lambda.body, registry, part_ports)?
        )),
        ExprKind::List(_) | ExprKind::Vector(_) => {
            let items = expr_list_items(expr, "component placement form")?;
            let head = items.first().and_then(expr_identifier);
            if head.as_deref() == Some("quote") {
                return Ok(expr.to_string());
            }
            if head.as_deref() == Some("place-component") {
                return rewrite_place_component(&items, registry, part_ports).map_err(
                    |mut error| {
                        if error.primary_span.is_none() {
                            if let Some(span) = expr_source_span(expr) {
                                error = error.with_span(span);
                            }
                        }
                        error
                    },
                );
            }
            let output_instance = if matches!(head.as_deref(), Some("part") | Some("feature")) {
                items.get(1).and_then(expr_identifier)
            } else {
                None
            };
            let rendered = items
                .iter()
                .enumerate()
                .filter_map(|(index, item)| {
                    if index > 0
                        && matches!(
                            head.as_deref(),
                            Some("define-component") | Some("part") | Some("feature")
                        )
                        && is_ports_clause(item)
                    {
                        None
                    } else {
                        Some(
                            rewrite_component_placement_form(item, registry, part_ports).map_err(
                                |mut error| {
                                    if let Some(instance_id) = output_instance.as_deref() {
                                        if !error.message.starts_with("Output instance `") {
                                            error.message = format!(
                                                "Output instance `{instance_id}` placement failed: {}",
                                                error.message
                                            )
                                            .into();
                                        }
                                    }
                                    error
                                },
                            ),
                        )
                    }
                })
                .collect::<CoreResult<Vec<_>>>()?;
            Ok(format!("({})", rendered.join(" ")))
        }
        other => Ok(other.to_string()),
    }
}

fn rewrite_place_component(
    items: &[ExprKind],
    registry: &BTreeMap<String, ComponentDefinition>,
    part_ports: &BTreeMap<String, BTreeMap<String, ComponentPortTemplate>>,
) -> CoreResult<String> {
    let geometry = items.get(1).ok_or_else(|| {
        CompilerError::new(
            CompilerErrorKind::Parse,
            "`place-component` requires a component invocation.",
        )
    })?;
    let geometry_items = expr_list_items(geometry, "placed component invocation")?;
    let component_id = geometry_items
        .first()
        .and_then(expr_identifier)
        .ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Parse,
                "`place-component` first argument must invoke a named component.",
            )
        })?;
    let component = registry.get(&component_id).ok_or_else(|| {
        CompilerError::new(
            CompilerErrorKind::Resolve,
            format!("`place-component` references unknown component `{component_id}`."),
        )
    })?;

    let mut from = None;
    let mut to = None;
    let mut normal_mode = None;
    let mut roll_degrees = 0.0;
    let mut offset = ["0".to_string(), "0".to_string(), "0".to_string()];
    let mut anonymous_nonzero_offset = false;
    let mut mirror_axis = None;
    let mut index = 2usize;
    while index < items.len() {
        let keyword = instantiation_keyword_name(&items[index]).ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Parse,
                "`place-component` options must be keywords.",
            )
        })?;
        let value = items.get(index + 1).ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Parse,
                format!("`place-component` option `:{keyword}` needs a value."),
            )
        })?;
        match keyword.as_str() {
            "from" => from = expr_identifier(value),
            "to" => to = Some(parse_port_reference(value)?),
            "normal" => {
                normal_mode = Some(match expr_identifier(value).as_deref() {
                    Some("aligned") => MateNormalMode::Aligned,
                    Some("opposed") => MateNormalMode::Opposed,
                    _ => {
                        return Err(CompilerError::new(
                            CompilerErrorKind::Resolve,
                            "`place-component :normal` must be `aligned` or `opposed`.",
                        ))
                    }
                })
            }
            "roll" => roll_degrees = expr_number_value(value, "place-component roll")?,
            "offset" => {
                let coordinates = parse_vec3_expressions(value, "place-component offset")?;
                anonymous_nonzero_offset = coordinates.iter().any(|coordinate| {
                    expr_numeric_literal(coordinate)
                        .is_some_and(|(number, _)| number.abs() > f64::EPSILON)
                });
                offset = coordinates.map(|coordinate| coordinate.to_string())
            }
            "mirror" => {
                mirror_axis = match expr_identifier(value).as_deref() {
                    Some("none") => None,
                    Some("x") => Some(MirrorAxis::X),
                    Some("y") => Some(MirrorAxis::Y),
                    _ => {
                        return Err(CompilerError::new(
                            CompilerErrorKind::Resolve,
                            "`place-component :mirror` must be `none`, `x`, or `y`.",
                        ))
                    }
                }
            }
            other => {
                return Err(CompilerError::new(
                    CompilerErrorKind::UnsupportedFeature,
                    format!("`place-component` does not support `:{other}`."),
                ))
            }
        }
        index += 2;
    }

    let from = from.ok_or_else(|| {
        CompilerError::new(
            CompilerErrorKind::Parse,
            "`place-component` requires `:from port`.",
        )
    })?;
    let source_port = component
        .ports
        .iter()
        .find(|port| port.port_id == from)
        .ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Resolve,
                format!("Component `{component_id}` has no port `{from}`."),
            )
        })?;
    let (target_part, target_port_id) = to.ok_or_else(|| {
        CompilerError::new(
            CompilerErrorKind::Parse,
            "`place-component` requires `:to (port-ref part port)`.",
        )
    })?;
    let target_port = part_ports
        .get(&target_part)
        .and_then(|ports| ports.get(&target_port_id))
        .ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Resolve,
                format!(
                    "Target port `{target_part}.{target_port_id}` does not exist for source `{component_id}.{from}`; sourceFrame={}, sourceFit={}.",
                    render_component_frame_template(&source_port.frame),
                    render_port_fit_template(&source_port.params)
                ),
            )
        })?;
    if anonymous_nonzero_offset
        && (!source_port.params.is_empty() || !target_port.params.is_empty())
    {
        let names = source_port
            .params
            .keys()
            .chain(target_port.params.keys())
            .cloned()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>()
            .join(", ");
        return Err(CompilerError::new(
            CompilerErrorKind::Resolve,
            format!(
                "Mate `{component_id}.{from}` -> `{target_part}.{target_port_id}` uses an anonymous non-zero offset while fit metadata is declared ({names}); reference a named fit parameter instead."
            ),
        ));
    }
    let normal_mode = normal_mode.ok_or_else(|| {
        CompilerError::new(
            CompilerErrorKind::Parse,
            "`place-component` requires explicit `:normal aligned|opposed`.",
        )
    })?;
    let component_args =
        resolve_component_argument_sources(component, &geometry_items[1..], registry)?;
    let source_axes = resolve_component_frame_axes(
        &source_port.frame,
        &component_args,
        &format!("component `{component_id}` port `{from}`"),
    )?;
    let target_axes = resolve_component_frame_axes(
        &target_port.frame,
        &BTreeMap::new(),
        &format!("part `{target_part}` port `{target_port_id}`"),
    )?;
    let placement_context = format!(
        "mate `{component_id}.{from}` -> `{target_part}.{target_port_id}`; sourceFrame={source_axes:?}; targetFrame={target_axes:?}; sourceFit={}; targetFit={}",
        render_port_fit_template(&source_port.params),
        render_port_fit_template(&target_port.params)
    );
    validate_port_compatibility(
        &source_port.type_id,
        &source_port.compatible_with,
        &target_port.type_id,
        &target_port.compatible_with,
        &placement_context,
    )
    .map_err(|error| CompilerError::new(CompilerErrorKind::Resolve, error.message))?;
    let solved = solve_mate(
        &source_axes,
        &target_axes,
        MateModifiers {
            normal_mode,
            roll_degrees,
            offset: [0.0; 3],
            mirror_axis,
        },
        &placement_context,
    )
    .map_err(|error| CompilerError::new(CompilerErrorKind::Resolve, error.message))?;

    let mut geometry = rewrite_component_placement_form(geometry, registry, part_ports)?;
    if let Some(axis) = solved.mirror_axis {
        let axis = match axis {
            MirrorAxis::X => "x",
            MirrorAxis::Y => "y",
        };
        geometry = format!("(mirror \"{axis}\" 0 {geometry})");
    }
    let frame = solved.placement_frame;
    let mut source_origin = source_port
        .frame
        .origin
        .each_ref()
        .map(|coordinate| substitute_component_expression(coordinate, &component_args));
    if let Some(axis) = solved.mirror_axis {
        match axis {
            MirrorAxis::X => source_origin[0] = negate_expression(&source_origin[0]),
            MirrorAxis::Y => source_origin[1] = negate_expression(&source_origin[1]),
        }
    }
    let target_origin = target_port.frame.origin.each_ref().map(ToString::to_string);
    let solved_origin =
        solve_symbolic_origin(target_origin, &target_axes, offset, source_origin, &frame);
    Ok(format!(
        "(place (plane :origin {} :x {} :normal {}) {})",
        render_expression_vec3(solved_origin),
        render_vec3(frame.x_axis),
        render_vec3(frame.z_axis),
        geometry
    ))
}

fn resolve_component_argument_sources(
    definition: &ComponentDefinition,
    args: &[ExprKind],
    registry: &BTreeMap<String, ComponentDefinition>,
) -> CoreResult<BTreeMap<String, String>> {
    let signature_keys = definition
        .entries
        .iter()
        .map(|entry| entry.key.clone())
        .collect::<Vec<_>>();
    let mut overrides = BTreeMap::new();
    let mut index = 0usize;
    while index < args.len() {
        let keyword = instantiation_keyword_name(&args[index]).ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Resolve,
                format!(
                    "Component `{}` placement invocation requires keyword arguments.",
                    definition.name
                ),
            )
        })?;
        if !signature_keys.iter().any(|key| key == &keyword) {
            return Err(CompilerError::new(
                CompilerErrorKind::Resolve,
                format!(
                    "Component `{}` has no parameter `:{keyword}`. Signature: ({}).",
                    definition.name,
                    signature_keys.join(" ")
                ),
            ));
        }
        let value = args.get(index + 1).ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Resolve,
                format!(
                    "Component `{}` keyword `:{keyword}` is missing a value.",
                    definition.name
                ),
            )
        })?;
        if overrides
            .insert(keyword.clone(), rewrite_component_calls(value, registry)?)
            .is_some()
        {
            return Err(CompilerError::new(
                CompilerErrorKind::Resolve,
                format!(
                    "Component `{}` keyword `:{keyword}` is given more than once.",
                    definition.name
                ),
            ));
        }
        index += 2;
    }
    for entry in &definition.entries {
        if !overrides.contains_key(&entry.key) {
            let default = entry.default_source.clone().ok_or_else(|| {
                CompilerError::new(
                    CompilerErrorKind::Resolve,
                    format!(
                        "Component `{}` requires `:{}` for port-frame evaluation.",
                        definition.name, entry.key
                    ),
                )
            })?;
            overrides.insert(entry.key.clone(), default);
        }
    }
    Ok(overrides)
}

fn resolve_component_frame_axes(
    frame: &ComponentFrameTemplate,
    bindings: &BTreeMap<String, String>,
    label: &str,
) -> CoreResult<PlacementFrame> {
    let x_axis = evaluate_component_vec3(&frame.x_axis, bindings, &format!("{label} xAxis"))?;
    let z_axis = evaluate_component_vec3(&frame.z_axis, bindings, &format!("{label} zAxis"))?;
    PlacementFrame::from_origin_x_z([0.0; 3], x_axis, z_axis, label)
        .map_err(|error| CompilerError::new(CompilerErrorKind::Resolve, error.message))
}

fn evaluate_component_vec3(
    values: &[ExprKind; 3],
    bindings: &BTreeMap<String, String>,
    label: &str,
) -> CoreResult<[f64; 3]> {
    Ok([
        evaluate_component_number(&values[0], bindings, &mut BTreeSet::new(), label)?,
        evaluate_component_number(&values[1], bindings, &mut BTreeSet::new(), label)?,
        evaluate_component_number(&values[2], bindings, &mut BTreeSet::new(), label)?,
    ])
}

fn evaluate_component_number(
    expr: &ExprKind,
    bindings: &BTreeMap<String, String>,
    resolving: &mut BTreeSet<String>,
    label: &str,
) -> CoreResult<f64> {
    evaluate_component_number_with_parameters(expr, bindings, &BTreeMap::new(), resolving, label)
}

fn evaluate_component_number_with_parameters(
    expr: &ExprKind,
    bindings: &BTreeMap<String, String>,
    parameters: &BTreeMap<String, f64>,
    resolving: &mut BTreeSet<String>,
    label: &str,
) -> CoreResult<f64> {
    if let Some((value, _)) = expr_numeric_literal(expr) {
        if value.is_finite() {
            return Ok(value);
        }
    }
    if let Some(name) = expr_identifier(expr) {
        if let Some(value) = parameters.get(&name) {
            return Ok(*value);
        }
        if let Some(source) = bindings.get(&name) {
            if !resolving.insert(name.clone()) {
                return Err(CompilerError::new(
                    CompilerErrorKind::Resolve,
                    format!("{label} contains cyclic parameter `{name}`."),
                ));
            }
            let forms = Parser::parse_without_lowering(source)
                .map_err(|error| compiler_error(CompilerErrorKind::Parse, error))?;
            let value = forms.first().ok_or_else(|| {
                CompilerError::new(
                    CompilerErrorKind::Resolve,
                    format!("{label} parameter `{name}` has no numeric expression."),
                )
            })?;
            let result = evaluate_component_number_with_parameters(
                value, bindings, parameters, resolving, label,
            );
            resolving.remove(&name);
            return result;
        }
    }
    let items = expr_list_items(expr, label)?;
    let operation = items.first().and_then(expr_identifier).ok_or_else(|| {
        CompilerError::new(
            CompilerErrorKind::TypeMismatch,
            format!("{label} expected a numeric expression, received `{expr}`."),
        )
    })?;
    let values = items
        .iter()
        .skip(1)
        .map(|value| {
            evaluate_component_number_with_parameters(value, bindings, parameters, resolving, label)
        })
        .collect::<CoreResult<Vec<_>>>()?;
    let value = match operation.as_str() {
        "+" => values.iter().sum(),
        "*" => values.iter().product(),
        "-" if values.len() == 1 => -values[0],
        "-" if !values.is_empty() => values[1..].iter().fold(values[0], |acc, value| acc - value),
        "/" if values.len() >= 2 => values[1..].iter().fold(values[0], |acc, value| acc / value),
        "min" if !values.is_empty() => values.iter().copied().fold(f64::INFINITY, f64::min),
        "max" if !values.is_empty() => values.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        _ => {
            return Err(CompilerError::new(
                CompilerErrorKind::TypeMismatch,
                format!(
                    "{label} expression `{expr}` is not statically numeric; supported axis operators are +, -, *, /, min, and max."
                ),
            ))
        }
    };
    if !value.is_finite() {
        return Err(CompilerError::new(
            CompilerErrorKind::Resolve,
            format!("{label} resolved to non-finite value from `{expr}`."),
        ));
    }
    Ok(value)
}

fn substitute_component_expression(expr: &ExprKind, bindings: &BTreeMap<String, String>) -> String {
    if let Some(name) = expr_identifier(expr) {
        if let Some(value) = bindings.get(&name) {
            return value.clone();
        }
    }
    match expr {
        ExprKind::List(_) | ExprKind::Vector(_) => expr_list_items(expr, "frame expression")
            .map(|items| {
                format!(
                    "({})",
                    items
                        .iter()
                        .map(|item| substitute_component_expression(item, bindings))
                        .collect::<Vec<_>>()
                        .join(" ")
                )
            })
            .unwrap_or_else(|_| expr.to_string()),
        ExprKind::If(value) => format!(
            "(if {} {} {})",
            substitute_component_expression(&value.test_expr, bindings),
            substitute_component_expression(&value.then_expr, bindings),
            substitute_component_expression(&value.else_expr, bindings)
        ),
        ExprKind::Quote(_) => expr.to_string(),
        _ => expr.to_string(),
    }
}

fn solve_symbolic_origin(
    target_origin: [String; 3],
    target_axes: &PlacementFrame,
    offset: [String; 3],
    source_origin: [String; 3],
    placement: &PlacementFrame,
) -> [String; 3] {
    let target_basis = [target_axes.x_axis, target_axes.y_axis, target_axes.z_axis];
    let placement_basis = [placement.x_axis, placement.y_axis, placement.z_axis];
    std::array::from_fn(|row| {
        let mut terms = vec![target_origin[row].clone()];
        for column in 0..3 {
            terms.push(scale_expression(target_basis[column][row], &offset[column]));
        }
        for column in 0..3 {
            terms.push(scale_expression(
                -placement_basis[column][row],
                &source_origin[column],
            ));
        }
        sum_expressions(terms)
    })
}

fn scale_expression(coefficient: f64, expression: &str) -> String {
    if coefficient.abs() < 1.0e-12 {
        "0".to_string()
    } else if (coefficient - 1.0).abs() < 1.0e-12 {
        expression.to_string()
    } else if (coefficient + 1.0).abs() < 1.0e-12 {
        negate_expression(expression)
    } else {
        format!(
            "(* {} {})",
            render_placement_number(coefficient),
            expression
        )
    }
}

fn negate_expression(expression: &str) -> String {
    format!("(- {expression})")
}

fn sum_expressions(terms: Vec<String>) -> String {
    let terms = terms
        .into_iter()
        .filter(|term| term != "0")
        .collect::<Vec<_>>();
    match terms.as_slice() {
        [] => "0".to_string(),
        [only] => only.clone(),
        _ => format!("(+ {})", terms.join(" ")),
    }
}

fn render_expression_vec3(value: [String; 3]) -> String {
    format!("(list {} {} {})", value[0], value[1], value[2])
}

fn parse_port_reference(expr: &ExprKind) -> CoreResult<(String, String)> {
    let items = expr_list_items(expr, "port reference")?;
    if items.first().and_then(expr_identifier).as_deref() != Some("port-ref") || items.len() != 3 {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            "Port reference must be `(port-ref part-id port-id)`.",
        ));
    }
    let part = expr_identifier(&items[1]).ok_or_else(|| {
        CompilerError::new(
            CompilerErrorKind::Parse,
            "Port reference part id must be a literal symbol.",
        )
    })?;
    let port = expr_identifier(&items[2]).ok_or_else(|| {
        CompilerError::new(
            CompilerErrorKind::Parse,
            "Port reference port id must be a literal symbol.",
        )
    })?;
    Ok((part, port))
}

fn render_vec3(value: [f64; 3]) -> String {
    format!(
        "'({} {} {})",
        render_placement_number(value[0]),
        render_placement_number(value[1]),
        render_placement_number(value[2])
    )
}

fn render_component_frame_template(frame: &ComponentFrameTemplate) -> String {
    format!(
        "origin={}, xAxis={}, zAxis={}",
        render_expression_vec3(frame.origin.each_ref().map(ToString::to_string)),
        render_expression_vec3(frame.x_axis.each_ref().map(ToString::to_string)),
        render_expression_vec3(frame.z_axis.each_ref().map(ToString::to_string))
    )
}

fn render_port_fit_template(params: &BTreeMap<String, ExprKind>) -> String {
    if params.is_empty() {
        return "{}".to_string();
    }
    format!(
        "{{{}}}",
        params
            .iter()
            .map(|(key, value)| format!("{key}={value}"))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

fn render_placement_number(value: f64) -> String {
    let value = if value.abs() < 1.0e-12 { 0.0 } else { value };
    let mut rendered = format!("{value:.12}");
    while rendered.contains('.') && rendered.ends_with('0') {
        rendered.pop();
    }
    if rendered.ends_with('.') {
        rendered.pop();
    }
    if rendered.is_empty() || rendered == "-0" {
        "0".to_string()
    } else {
        rendered
    }
}

/// Lowers `define-component` definitions and keyword instantiations into plain
/// `define` + positional calls, shared by both compile paths: the expanded-AST
/// path inlines the resulting helper functions (fresh node ids, call-site span
/// on the expansion root) and the Steel runtime path evaluates them as plain
/// lambdas. Sources without `define-component` pass through byte-identical.
fn lower_component_definitions_source(source: &str) -> CoreResult<String> {
    if !source.contains("(define-component") {
        return Ok(source.to_string());
    }
    let forms = Parser::parse_without_lowering(source)
        .map_err(|err| compiler_error(CompilerErrorKind::Parse, err))?;

    let mut definitions: Vec<ComponentDefinition> = Vec::new();
    for form in &forms {
        collect_component_definitions(form, &mut definitions)?;
    }
    let mut registry: BTreeMap<String, ComponentDefinition> = BTreeMap::new();
    for definition in &definitions {
        if registry
            .insert(definition.name.clone(), definition.clone())
            .is_some()
        {
            return Err(CompilerError::new(
                CompilerErrorKind::Parse,
                format!("Component `{}` is defined more than once.", definition.name),
            ));
        }
    }

    let top_level_bindings = collect_top_level_define_names(&forms);
    for definition in &definitions {
        check_component_closedness(definition, &registry, &top_level_bindings)?;
    }
    check_component_graph(&definitions, &registry)?;

    let mut out = String::new();
    for definition in &definitions {
        let keys = definition
            .entries
            .iter()
            .map(|entry| entry.key.clone())
            .collect::<Vec<_>>()
            .join(" ");
        let body = rewrite_component_calls(&definition.body, &registry)?;
        out.push_str(&format!(
            "(define ({} {}) {})\n",
            definition.name, keys, body
        ));
    }
    for form in &forms {
        if component_definition_items(form).is_some() {
            continue;
        }
        out.push_str(&rewrite_component_calls_without_definitions(
            form, &registry,
        )?);
        out.push('\n');
    }
    Ok(out)
}

fn component_definition_items(form: &ExprKind) -> Option<Vec<ExprKind>> {
    let items = expr_list_items(form, "form").ok()?;
    if items.first().and_then(expr_identifier).as_deref() == Some("define-component") {
        Some(items)
    } else {
        None
    }
}

fn collect_top_level_define_names(forms: &[ExprKind]) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for form in forms {
        if let ExprKind::Define(definition) = form {
            if let Some(name) = expr_identifier(&definition.name).or_else(|| {
                expr_list_items(&definition.name, "define signature")
                    .ok()
                    .and_then(|signature| signature.first().and_then(expr_identifier))
            }) {
                names.insert(name);
            }
            continue;
        }
        let Ok(items) = expr_list_items(form, "top-level form") else {
            continue;
        };
        if items.first().and_then(expr_head_name).as_deref() != Some("define") {
            continue;
        }
        let Some(name_expr) = items.get(1) else {
            continue;
        };
        if let Some(name) = expr_identifier(name_expr).or_else(|| {
            expr_list_items(name_expr, "define signature")
                .ok()
                .and_then(|signature| signature.first().and_then(expr_identifier))
        }) {
            names.insert(name);
        }
    }
    names
}

fn collect_component_definitions(
    form: &ExprKind,
    definitions: &mut Vec<ComponentDefinition>,
) -> CoreResult<()> {
    if let Some(items) = component_definition_items(form) {
        definitions.push(parse_component_definition(&items)?);
        return Ok(());
    }
    // Also lift definitions written as direct model clauses.
    if let Ok(items) = expr_list_items(form, "form") {
        if items.first().and_then(expr_head_name).as_deref() == Some("model") {
            for clause in items.iter().skip(1) {
                if let Some(clause_items) = component_definition_items(clause) {
                    definitions.push(parse_component_definition(&clause_items)?);
                }
            }
        }
    }
    Ok(())
}

fn parse_component_definition(items: &[ExprKind]) -> CoreResult<ComponentDefinition> {
    if items.len() < 4 {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            "`define-component` needs a name, a signature list, and a geometry body.",
        ));
    }
    let name = expr_identifier(&items[1]).ok_or_else(|| {
        CompilerError::new(
            CompilerErrorKind::Parse,
            "`define-component` name must be a symbol.",
        )
    })?;
    let signature_items = expr_list_items(&items[2], "component signature")?;
    let mut entries = Vec::new();
    for entry in &signature_items {
        entries.push(parse_component_signature_entry(&name, entry)?);
    }
    let mut ports = Vec::new();
    let mut seen_ports = BTreeSet::new();
    let mut verify_clauses = Vec::new();
    let mut geometry = Vec::new();
    for form in items.iter().skip(3) {
        let head = expr_list_items(form, "component body form")
            .ok()
            .and_then(|body_items| body_items.first().and_then(expr_identifier));
        match head.as_deref() {
            Some("ports") => {
                for port in parse_ports_clause(&name, form)? {
                    if !seen_ports.insert(port.port_id.clone()) {
                        return Err(CompilerError::new(
                            CompilerErrorKind::Resolve,
                            format!(
                                "Component `{name}` defines port `{}` more than once.",
                                port.port_id
                            ),
                        ));
                    }
                    ports.push(port);
                }
            }
            Some("verify") => verify_clauses.push(form.clone()),
            _ => geometry.push(form.clone()),
        }
    }
    if geometry.len() != 1 {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            format!(
                "Component `{}` body must be a single geometry expression (plus optional `(verify ...)` clauses); found {} geometry forms.",
                name,
                geometry.len()
            ),
        ));
    }
    Ok(ComponentDefinition {
        name,
        entries,
        ports,
        body: geometry.remove(0),
        verify_clauses,
    })
}

fn parse_component_signature_entry(
    component: &str,
    entry: &ExprKind,
) -> CoreResult<ComponentSignatureEntry> {
    let items = expr_list_items(entry, "component signature entry")?;
    if items.len() < 2 {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            format!(
                "Component `{}` signature entries are `(kind key [default] [:keyword value ...])`.",
                component
            ),
        ));
    }
    let key = expr_identifier(&items[1]).ok_or_else(|| {
        CompilerError::new(
            CompilerErrorKind::Parse,
            format!(
                "Component `{}` signature entry key must be a symbol.",
                component
            ),
        )
    })?;
    let mut default_source = None;
    let mut index = 2usize;
    while index < items.len() {
        if let Some(keyword) = instantiation_keyword_name(&items[index]) {
            if index + 1 >= items.len() {
                return Err(CompilerError::new(
                    CompilerErrorKind::Parse,
                    format!(
                        "Component `{}` signature entry `{}` has keyword `:{}` without a value.",
                        component, key, keyword
                    ),
                ));
            }
            index += 2;
            continue;
        }
        if default_source.is_some() {
            return Err(CompilerError::new(
                CompilerErrorKind::Parse,
                format!(
                    "Component `{}` signature entry `{}` has more than one default value.",
                    component, key
                ),
            ));
        }
        default_source = Some(items[index].to_string());
        index += 1;
    }
    Ok(ComponentSignatureEntry {
        key,
        default_source,
    })
}

fn instantiation_keyword_name(expr: &ExprKind) -> Option<String> {
    if let ExprKind::Atom(atom) = expr {
        match &atom.syn.ty {
            TokenType::Keyword(name) => {
                let normalized = normalize_keyword(&name.to_string());
                return normalized.strip_prefix(':').map(str::to_string);
            }
            TokenType::Identifier(name) => {
                let text = name.to_string();
                return text.strip_prefix(':').map(str::to_string);
            }
            _ => {}
        }
    }
    None
}

fn component_builtin_names() -> &'static BTreeSet<String> {
    use std::sync::OnceLock;
    static NAMES: OnceLock<BTreeSet<String>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let mut names = BTreeSet::new();
        for export in super::cad::MODULE.exports {
            names.insert((*export).to_string());
        }
        for export in super::core::MODULE.exports {
            names.insert((*export).to_string());
        }
        for export in super::params::MODULE.exports {
            names.insert((*export).to_string());
        }
        for builtin in [
            "+",
            "-",
            "*",
            "/",
            "=",
            "<",
            "<=",
            ">",
            ">=",
            "abs",
            "min",
            "max",
            "sqrt",
            "sin",
            "cos",
            "tan",
            "asin",
            "acos",
            "atan",
            "atan2",
            "floor",
            "ceiling",
            "round",
            "expt",
            "exp",
            "log",
            "modulo",
            "remainder",
            "quotient",
            "not",
            "and",
            "or",
            "if",
            "cond",
            "else",
            "when",
            "unless",
            "begin",
            "let",
            "let*",
            "lambda",
            "quote",
            "list",
            "cons",
            "car",
            "cdr",
            "cadr",
            "first",
            "second",
            "third",
            "list-ref",
            "length",
            "append",
            "reverse",
            "map",
            "filter",
            "fold",
            "foldl",
            "foldr",
            "reduce",
            "range",
            "apply",
            "take",
            "drop",
            "null?",
            "empty?",
            "list?",
            "even?",
            "odd?",
            "zero?",
            "signed-pow",
            "point",
            "verify",
            "tag",
            "metric",
            "expect",
        ] {
            names.insert(builtin.to_string());
        }
        names
    })
}

fn check_component_closedness(
    definition: &ComponentDefinition,
    registry: &BTreeMap<String, ComponentDefinition>,
    top_level_bindings: &BTreeSet<String>,
) -> CoreResult<()> {
    let mut bound: BTreeSet<String> = definition
        .entries
        .iter()
        .map(|entry| entry.key.clone())
        .collect();
    bound.extend(top_level_bindings.iter().cloned());
    let mut free = BTreeSet::new();
    collect_component_free_vars(&definition.body, &mut bound, registry, &mut free);
    for port in &definition.ports {
        for coordinate in &port.frame.origin {
            collect_component_free_vars(coordinate, &mut bound, registry, &mut free);
        }
        for coordinate in port.frame.x_axis.iter().chain(port.frame.z_axis.iter()) {
            collect_component_free_vars(coordinate, &mut bound, registry, &mut free);
        }
        for value in port.params.values() {
            collect_component_free_vars(value, &mut bound, registry, &mut free);
        }
    }
    if let Some(variable) = free.iter().next() {
        return Err(CompilerError::new(
            CompilerErrorKind::Resolve,
            format!(
                "Component `{}` references free variable `{}`. Components are closed: add `{}` to the signature, bind it inside the body, or declare an immutable top-level helper.",
                definition.name, variable, variable
            ),
        ));
    }
    Ok(())
}

/// Free-variable analysis over an authored expression using the compiler's
/// binding resolution (let/let*/lambda/repeat/build scopes, builtin table).
/// Used by component closedness checks and by component extraction.
#[doc(hidden)]
pub fn collect_free_variables(expr: &ExprKind, bound: &BTreeSet<String>) -> BTreeSet<String> {
    let registry = BTreeMap::new();
    let mut scope = bound.clone();
    let mut free = BTreeSet::new();
    collect_component_free_vars(expr, &mut scope, &registry, &mut free);
    free
}

fn collect_component_free_vars(
    expr: &ExprKind,
    bound: &mut BTreeSet<String>,
    registry: &BTreeMap<String, ComponentDefinition>,
    free: &mut BTreeSet<String>,
) {
    match expr {
        ExprKind::Atom(_) => {
            if instantiation_keyword_name(expr).is_some() {
                return;
            }
            if let Some(name) = expr_identifier(expr) {
                if parse_suffixed_unit_literal(&name).is_some() {
                    return;
                }
                if !bound.contains(&name)
                    && !component_builtin_names().contains(&name)
                    && !registry.contains_key(&name)
                {
                    free.insert(name);
                }
            }
        }
        ExprKind::Quote(_) => {}
        ExprKind::If(if_expr) => {
            collect_component_free_vars(&if_expr.test_expr, bound, registry, free);
            collect_component_free_vars(&if_expr.then_expr, bound, registry, free);
            collect_component_free_vars(&if_expr.else_expr, bound, registry, free);
        }
        ExprKind::Begin(begin) => {
            for item in &begin.exprs {
                collect_component_free_vars(item, bound, registry, free);
            }
        }
        ExprKind::Let(let_expr) => {
            let mut scope = bound.clone();
            for (name_expr, value_expr) in &let_expr.bindings {
                collect_component_free_vars(value_expr, bound, registry, free);
                if let Some(name) = expr_identifier(name_expr) {
                    scope.insert(name);
                }
            }
            collect_component_free_vars(&let_expr.body_expr, &mut scope, registry, free);
        }
        ExprKind::LambdaFunction(lambda) => {
            let mut scope = bound.clone();
            for arg in &lambda.args {
                bind_pattern_names(arg, &mut scope);
            }
            collect_component_free_vars(&lambda.body, &mut scope, registry, free);
        }
        ExprKind::List(_) | ExprKind::Vector(_) => {
            let Ok(items) = expr_list_items(expr, "component body form") else {
                return;
            };
            let head = items.first().and_then(expr_head_name);
            match head.as_deref() {
                Some("quote") => {}
                Some("let") | Some("let*") if items.len() >= 3 => {
                    let sequential = head.as_deref() == Some("let*");
                    let mut scope = bound.clone();
                    if let Ok(bindings) = expr_list_items(&items[1], "let bindings") {
                        for binding in &bindings {
                            if let Ok(pair) = expr_list_items(binding, "let binding") {
                                if pair.len() == 2 {
                                    if sequential {
                                        collect_component_free_vars(
                                            &pair[1], &mut scope, registry, free,
                                        );
                                    } else {
                                        collect_component_free_vars(
                                            &pair[1], bound, registry, free,
                                        );
                                    }
                                    if let Some(name) = expr_identifier(&pair[0]) {
                                        scope.insert(name);
                                    }
                                }
                            }
                        }
                    }
                    for item in items.iter().skip(2) {
                        collect_component_free_vars(item, &mut scope, registry, free);
                    }
                }
                Some("lambda") if items.len() >= 3 => {
                    let mut scope = bound.clone();
                    if let Ok(params) = expr_list_items(&items[1], "lambda params") {
                        for param in &params {
                            bind_pattern_names(param, &mut scope);
                        }
                    } else {
                        bind_pattern_names(&items[1], &mut scope);
                    }
                    for item in items.iter().skip(2) {
                        collect_component_free_vars(item, &mut scope, registry, free);
                    }
                }
                Some("mirror")
                    if items
                        .get(1)
                        .and_then(expr_identifier)
                        .as_deref()
                        .is_some_and(|axis| matches!(axis, "x" | "y" | "z")) =>
                {
                    // Axis symbols are syntax literals, not lexical references.
                    for item in items.iter().skip(2) {
                        collect_component_free_vars(item, bound, registry, free);
                    }
                }
                Some("sampled-radial-loft") if items.len() >= 2 => {
                    let mut scope = bound.clone();
                    if let Ok(binders) = expr_list_items(&items[1], "radial loft binders") {
                        for binder in &binders {
                            bind_pattern_names(binder, &mut scope);
                        }
                    }
                    for option in items[2..].chunks(2) {
                        if let Some(value) = option.get(1) {
                            let scoped = matches!(
                                instantiation_keyword_name(&option[0]).as_deref(),
                                Some("radius" | "z-map" | "z_map")
                            );
                            collect_component_free_vars(
                                value,
                                if scoped { &mut scope } else { bound },
                                registry,
                                free,
                            );
                        }
                    }
                }
                Some("for-union" | "for-compound") if items.len() >= 3 => {
                    let mut scope = bound.clone();
                    if let Ok(binding) = expr_list_items(&items[1], "for binding") {
                        // The count is evaluated outside the loop variable's scope.
                        for value in binding.iter().skip(1) {
                            collect_component_free_vars(value, bound, registry, free);
                        }
                        if let Some(name) = binding.first().and_then(expr_identifier) {
                            scope.insert(name);
                        }
                    }
                    for item in items.iter().skip(2) {
                        collect_component_free_vars(item, &mut scope, registry, free);
                    }
                }
                Some("repeat")
                | Some("repeat-union")
                | Some("repeat-compound")
                | Some("repeat-pick")
                    if items.len() >= 3 =>
                {
                    let mut scope = bound.clone();
                    if let Some(index_name) = items.get(1).and_then(expr_identifier) {
                        scope.insert(index_name);
                    }
                    for item in items.iter().skip(2) {
                        collect_component_free_vars(item, &mut scope, registry, free);
                    }
                }
                Some("build") => {
                    let mut scope = bound.clone();
                    for item in items.iter().skip(1) {
                        if let Ok(clause) = expr_list_items(item, "build clause") {
                            let clause_head = clause.first().and_then(expr_identifier);
                            if clause_head.as_deref() == Some("shape") && clause.len() == 3 {
                                collect_component_free_vars(&clause[2], &mut scope, registry, free);
                                if let Some(name) = expr_identifier(&clause[1]) {
                                    scope.insert(name);
                                }
                                continue;
                            }
                        }
                        collect_component_free_vars(item, &mut scope, registry, free);
                    }
                }
                _ => {
                    for (index, item) in items.iter().enumerate() {
                        // Image foreground enum literals belong to extrude's syntax.
                        if head.as_deref() == Some("extrude")
                            && index > 0
                            && instantiation_keyword_name(&items[index - 1]).as_deref()
                                == Some("foreground")
                            && matches!(expr_identifier(item).as_deref(), Some("dark" | "light"))
                        {
                            continue;
                        }
                        // Operators and literal list heads use the same atom rules.
                        collect_component_free_vars(item, bound, registry, free);
                    }
                }
            }
        }
        _ => {}
    }
}

fn bind_pattern_names(pattern: &ExprKind, scope: &mut BTreeSet<String>) {
    if let Some(name) = expr_identifier(pattern) {
        scope.insert(name);
        return;
    }
    if let Ok(items) = expr_list_items(pattern, "binding pattern") {
        for item in &items {
            bind_pattern_names(item, scope);
        }
    }
}

fn check_component_graph(
    definitions: &[ComponentDefinition],
    registry: &BTreeMap<String, ComponentDefinition>,
) -> CoreResult<()> {
    fn depth_of(
        name: &str,
        registry: &BTreeMap<String, ComponentDefinition>,
        stack: &mut Vec<String>,
        memo: &mut BTreeMap<String, usize>,
    ) -> CoreResult<usize> {
        if let Some(depth) = memo.get(name) {
            return Ok(*depth);
        }
        if stack.iter().any(|entry| entry == name) {
            let mut chain = stack.clone();
            chain.push(name.to_string());
            return Err(CompilerError::new(
                CompilerErrorKind::UnsupportedFeature,
                format!(
                    "Component instantiation cycle detected: {}.",
                    chain.join(" -> ")
                ),
            ));
        }
        let Some(definition) = registry.get(name) else {
            return Ok(0);
        };
        stack.push(name.to_string());
        let mut dependencies = BTreeSet::new();
        collect_component_dependencies(&definition.body, registry, &mut dependencies);
        let mut depth = 1usize;
        for dependency in &dependencies {
            depth = depth.max(1 + depth_of(dependency, registry, stack, memo)?);
        }
        stack.pop();
        if depth > COMPONENT_MAX_NESTING_DEPTH {
            return Err(CompilerError::new(
                CompilerErrorKind::UnsupportedFeature,
                format!(
                    "Component `{}` exceeds the maximum component nesting depth of {}.",
                    name, COMPONENT_MAX_NESTING_DEPTH
                ),
            ));
        }
        memo.insert(name.to_string(), depth);
        Ok(depth)
    }

    let mut memo = BTreeMap::new();
    for definition in definitions {
        let mut stack = Vec::new();
        depth_of(&definition.name, registry, &mut stack, &mut memo)?;
    }
    Ok(())
}

fn collect_component_dependencies(
    expr: &ExprKind,
    registry: &BTreeMap<String, ComponentDefinition>,
    dependencies: &mut BTreeSet<String>,
) {
    match expr {
        ExprKind::Quote(_) => {}
        ExprKind::List(_) | ExprKind::Vector(_) => {
            let Ok(items) = expr_list_items(expr, "component body form") else {
                return;
            };
            if let Some(head) = items.first().and_then(expr_identifier) {
                if head == "quote" {
                    return;
                }
                if registry.contains_key(&head) {
                    dependencies.insert(head);
                }
            }
            for item in &items {
                collect_component_dependencies(item, registry, dependencies);
            }
        }
        ExprKind::If(if_expr) => {
            collect_component_dependencies(&if_expr.test_expr, registry, dependencies);
            collect_component_dependencies(&if_expr.then_expr, registry, dependencies);
            collect_component_dependencies(&if_expr.else_expr, registry, dependencies);
        }
        ExprKind::Let(let_expr) => {
            for (_, value_expr) in &let_expr.bindings {
                collect_component_dependencies(value_expr, registry, dependencies);
            }
            collect_component_dependencies(&let_expr.body_expr, registry, dependencies);
        }
        ExprKind::LambdaFunction(lambda) => {
            collect_component_dependencies(&lambda.body, registry, dependencies);
        }
        ExprKind::Begin(begin) => {
            for item in &begin.exprs {
                collect_component_dependencies(item, registry, dependencies);
            }
        }
        _ => {}
    }
}

fn rewrite_component_calls_without_definitions(
    expr: &ExprKind,
    registry: &BTreeMap<String, ComponentDefinition>,
) -> CoreResult<String> {
    if let Ok(items) = expr_list_items(expr, "form") {
        if items.first().and_then(expr_head_name).as_deref() == Some("model") {
            let mut rendered = vec!["model".to_string()];
            for clause in items.iter().skip(1) {
                if component_definition_items(clause).is_some() {
                    continue;
                }
                rendered.push(rewrite_component_calls(clause, registry)?);
                rendered.extend(component_verify_clauses_for_model_clause(clause, registry)?);
            }
            return Ok(format!("({})", rendered.join(" ")));
        }
    }
    rewrite_component_calls(expr, registry)
}

/// Verify clauses authored inside `define-component` travel with each
/// instantiation: every `(part ...)`/`(feature ...)` clause that instantiates
/// components gains those components' verify clauses (transitively), with the
/// tag namespaced as `partkey/tag`. Identical clauses are emitted once.
fn component_verify_clauses_for_model_clause(
    clause: &ExprKind,
    registry: &BTreeMap<String, ComponentDefinition>,
) -> CoreResult<Vec<String>> {
    let Ok(items) = expr_list_items(clause, "model clause") else {
        return Ok(Vec::new());
    };
    let head = items.first().and_then(expr_head_name);
    if !matches!(head.as_deref(), Some("part") | Some("feature")) {
        return Ok(Vec::new());
    }
    let Some(part_key) = items.get(1).and_then(expr_identifier) else {
        return Ok(Vec::new());
    };

    let mut dependencies = BTreeSet::new();
    collect_component_dependencies(clause, registry, &mut dependencies);
    let mut rendered = Vec::new();
    let mut seen = BTreeSet::new();
    let mut visited = BTreeSet::new();
    for dependency in &dependencies {
        append_transitive_component_verifies(
            dependency,
            &part_key,
            registry,
            &mut visited,
            &mut seen,
            &mut rendered,
        )?;
    }
    Ok(rendered)
}

fn append_transitive_component_verifies(
    component: &str,
    part_key: &str,
    registry: &BTreeMap<String, ComponentDefinition>,
    visited: &mut BTreeSet<String>,
    seen: &mut BTreeSet<String>,
    rendered: &mut Vec<String>,
) -> CoreResult<()> {
    if !visited.insert(component.to_string()) {
        return Ok(());
    }
    let Some(definition) = registry.get(component) else {
        return Ok(());
    };
    for clause in &definition.verify_clauses {
        let namespaced = render_namespaced_verify_clause(clause, part_key, &definition.name)?;
        if seen.insert(namespaced.clone()) {
            rendered.push(namespaced);
        }
    }
    let mut nested = BTreeSet::new();
    collect_component_dependencies(&definition.body, registry, &mut nested);
    for dependency in &nested {
        append_transitive_component_verifies(
            dependency, part_key, registry, visited, seen, rendered,
        )?;
    }
    Ok(())
}

fn render_namespaced_verify_clause(
    clause: &ExprKind,
    part_key: &str,
    component: &str,
) -> CoreResult<String> {
    let items = expr_list_items(clause, "verify clause")?;
    let mut rendered = vec!["verify".to_string()];
    let mut saw_tag = false;
    for section in items.iter().skip(1) {
        let section_items = expr_list_items(section, "verify section")?;
        if section_items.first().and_then(expr_identifier).as_deref() == Some("tag") {
            let Some(tag) = section_items.get(1).and_then(expr_identifier) else {
                return Err(CompilerError::new(
                    CompilerErrorKind::Parse,
                    format!(
                        "Component `{}` verify clause needs `(tag symbol)` to namespace per instance.",
                        component
                    ),
                ));
            };
            rendered.push(format!("(tag {}/{})", part_key, tag));
            saw_tag = true;
        } else {
            rendered.push(section.to_string());
        }
    }
    if !saw_tag {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            format!(
                "Component `{}` verify clause needs a `(tag ...)` section to namespace per instance.",
                component
            ),
        ));
    }
    Ok(format!("({})", rendered.join(" ")))
}

fn rewrite_component_calls(
    expr: &ExprKind,
    registry: &BTreeMap<String, ComponentDefinition>,
) -> CoreResult<String> {
    match expr {
        ExprKind::Atom(_) => Ok(expr.to_string()),
        ExprKind::Quote(_) => Ok(expr.to_string()),
        ExprKind::Define(def) => Ok(format!(
            "(define {} {})",
            def.name,
            rewrite_component_calls(&def.body, registry)?
        )),
        ExprKind::Begin(begin) => {
            let rendered = begin
                .exprs
                .iter()
                .map(|item| rewrite_component_calls(item, registry))
                .collect::<CoreResult<Vec<_>>>()?;
            Ok(format!("(begin {})", rendered.join(" ")))
        }
        ExprKind::If(if_expr) => Ok(format!(
            "(if {} {} {})",
            rewrite_component_calls(&if_expr.test_expr, registry)?,
            rewrite_component_calls(&if_expr.then_expr, registry)?,
            rewrite_component_calls(&if_expr.else_expr, registry)?
        )),
        ExprKind::Let(let_expr) => {
            let bindings = let_expr
                .bindings
                .iter()
                .map(|(name, value)| {
                    Ok(format!(
                        "({} {})",
                        name,
                        rewrite_component_calls(value, registry)?
                    ))
                })
                .collect::<CoreResult<Vec<_>>>()?;
            Ok(format!(
                "(let ({}) {})",
                bindings.join(" "),
                rewrite_component_calls(&let_expr.body_expr, registry)?
            ))
        }
        ExprKind::LambdaFunction(lambda) => {
            let args = lambda
                .args
                .iter()
                .map(|arg| arg.to_string())
                .collect::<Vec<_>>()
                .join(" ");
            Ok(format!(
                "(lambda ({}) {})",
                args,
                rewrite_component_calls(&lambda.body, registry)?
            ))
        }
        ExprKind::List(_) | ExprKind::Vector(_) => {
            let items = expr_list_items(expr, "form")?;
            if let Some(head) = items.first().and_then(expr_identifier) {
                if head == "quote" {
                    return Ok(expr.to_string());
                }
                if let Some(definition) = registry.get(&head) {
                    return rewrite_component_instantiation(definition, &items[1..], registry);
                }
            }
            let rendered = items
                .iter()
                .map(|item| rewrite_component_calls(item, registry))
                .collect::<CoreResult<Vec<_>>>()?;
            Ok(format!("({})", rendered.join(" ")))
        }
        other => Ok(other.to_string()),
    }
}

fn rewrite_component_instantiation(
    definition: &ComponentDefinition,
    args: &[ExprKind],
    registry: &BTreeMap<String, ComponentDefinition>,
) -> CoreResult<String> {
    let signature_keys = definition
        .entries
        .iter()
        .map(|entry| entry.key.clone())
        .collect::<Vec<_>>();
    let mut overrides: BTreeMap<String, String> = BTreeMap::new();
    let mut index = 0usize;
    while index < args.len() {
        let Some(keyword) = instantiation_keyword_name(&args[index]) else {
            return Err(CompilerError::new(
                CompilerErrorKind::Resolve,
                format!(
                    "Component `{}` must be instantiated with keyword arguments, e.g. `({} :{} ...)`. Signature: ({}).",
                    definition.name,
                    definition.name,
                    signature_keys.first().map(String::as_str).unwrap_or("key"),
                    signature_keys.join(" ")
                ),
            ));
        };
        if !signature_keys.iter().any(|key| key == &keyword) {
            return Err(CompilerError::new(
                CompilerErrorKind::Resolve,
                format!(
                    "Component `{}` has no parameter `:{}`. Signature: ({}).",
                    definition.name,
                    keyword,
                    signature_keys.join(" ")
                ),
            ));
        }
        let Some(value_expr) = args.get(index + 1) else {
            return Err(CompilerError::new(
                CompilerErrorKind::Resolve,
                format!(
                    "Component `{}` keyword `:{}` is missing a value.",
                    definition.name, keyword
                ),
            ));
        };
        if overrides
            .insert(
                keyword.clone(),
                rewrite_component_calls(value_expr, registry)?,
            )
            .is_some()
        {
            return Err(CompilerError::new(
                CompilerErrorKind::Resolve,
                format!(
                    "Component `{}` keyword `:{}` is given more than once.",
                    definition.name, keyword
                ),
            ));
        }
        index += 2;
    }

    let mut positional = Vec::new();
    for entry in &definition.entries {
        if let Some(value) = overrides.remove(&entry.key) {
            positional.push(value);
        } else if let Some(default_source) = &entry.default_source {
            positional.push(default_source.clone());
        } else {
            return Err(CompilerError::new(
                CompilerErrorKind::Resolve,
                format!(
                    "Component `{}` requires `:{}` (no default). Signature: ({}).",
                    definition.name,
                    entry.key,
                    signature_keys.join(" ")
                ),
            ));
        }
    }
    if positional.is_empty() {
        Ok(format!("({})", definition.name))
    } else {
        Ok(format!("({} {})", definition.name, positional.join(" ")))
    }
}

fn expanded_ast_source_prelude() -> &'static str {
    "(require \"ecky/params\")\n(require \"ecky/cad\")\n"
}

fn collect_verify_macro_quote_offsets(expr: &ExprKind, offsets: &mut BTreeSet<usize>) {
    let ExprKind::List(list) = expr else {
        return;
    };
    let mut idx = 1;
    while idx < list.args.len() {
        let item = &list.args[idx];
        if let Some(keyword) = expr_name(item)
            .ok()
            .map(|name| normalize_keyword(&name))
            .and_then(|name| name.strip_prefix(':').map(str::to_string))
        {
            if keyword == "when" {
                if let Some(ExprKind::List(cond_list)) = list.args.get(idx + 1) {
                    offsets.insert(cond_list.location.start as usize);
                }
                idx += 2;
                continue;
            }
        }
        if let ExprKind::List(section_list) = item {
            if section_list
                .args
                .first()
                .and_then(|head| expr_name(head).ok())
                .as_deref()
                .is_some_and(|head| matches!(head, "when" | "unless" | "and" | "or"))
            {
                offsets.insert(section_list.location.start as usize);
            }
        }
        idx += 1;
    }
}

fn collect_verify_clause_quote_offsets_in_expr(expr: &ExprKind, offsets: &mut BTreeSet<usize>) {
    match expr {
        ExprKind::List(list) => {
            let Some(head) = list.args.first().and_then(|item| expr_name(item).ok()) else {
                return;
            };
            match head.as_str() {
                "verify" => {
                    collect_verify_macro_quote_offsets(expr, offsets);
                }
                "model" | "begin" => {
                    for child in list.args.iter().skip(1) {
                        collect_verify_clause_quote_offsets_in_expr(child, offsets);
                    }
                }
                "let" | "let*" => {
                    for child in list.args.iter().skip(2) {
                        collect_verify_clause_quote_offsets_in_expr(child, offsets);
                    }
                }
                _ => {}
            }
        }
        ExprKind::Begin(begin) => {
            for child in &begin.exprs {
                collect_verify_clause_quote_offsets_in_expr(child, offsets);
            }
        }
        ExprKind::Let(let_expr) => {
            collect_verify_clause_quote_offsets_in_expr(&let_expr.body_expr, offsets);
        }
        _ => {}
    }
}

fn collect_verify_clause_quote_offsets(source: &str) -> BTreeSet<usize> {
    let mut offsets = BTreeSet::new();
    if !source.contains("verify") {
        return offsets;
    }
    let Ok(forms) = Parser::parse_without_lowering(source) else {
        return offsets;
    };
    for form in &forms {
        collect_verify_clause_quote_offsets_in_expr(form, &mut offsets);
    }
    offsets
}

fn wrap_expanded_ast_source(source: &str) -> (String, Vec<u32>) {
    let verify_quote_offsets = collect_verify_clause_quote_offsets(source);
    let mut normalized = String::with_capacity(source.len() + 32 + verify_quote_offsets.len());
    let mut normalized_offsets = vec![0u32];
    let bytes = source.as_bytes();
    for (index, ch) in source.char_indices() {
        if verify_quote_offsets.contains(&index) {
            normalized.push('\'');
            normalized_offsets.push(index as u32);
        }

        let prev = index
            .checked_sub(1)
            .and_then(|prev_index| bytes.get(prev_index).copied());
        let next = bytes.get(index + 1).copied();
        let prev_is_keyword_boundary = index == 0
            || prev.is_some_and(|value| matches!(value, b' ' | b'\n' | b'\r' | b'\t' | b'('));
        let next_starts_keyword = next.is_some_and(|value| value.is_ascii_alphabetic());

        if ch == ':' && prev_is_keyword_boundary && next_starts_keyword {
            normalized.push('#');
            normalized_offsets.push(index as u32);
        }

        normalized.push(ch);
        for byte_offset in 0..ch.len_utf8() {
            normalized_offsets.push((index + byte_offset + 1) as u32);
        }
    }

    let prelude = expanded_ast_source_prelude();
    let mut wrapped = String::with_capacity(prelude.len() + normalized.len());
    wrapped.push_str(prelude);
    wrapped.push_str(&normalized);

    let mut wrapped_offsets = vec![0u32; prelude.len() + 1];
    wrapped_offsets.extend(normalized_offsets.into_iter().skip(1));
    (wrapped, wrapped_offsets)
}

fn wrap_expanded_ast_source_legacy(source: &str) -> String {
    wrap_expanded_ast_source(source).0
}

fn decode_expanded_expr(value: &ExprKind) -> ExprKind {
    match value {
        ExprKind::Atom(_) => value.clone(),
        ExprKind::If(if_expr) => {
            let mut decoded = (**if_expr).clone();
            decoded.test_expr = decode_expanded_expr(&decoded.test_expr);
            decoded.then_expr = decode_expanded_expr(&decoded.then_expr);
            decoded.else_expr = decode_expanded_expr(&decoded.else_expr);
            ExprKind::If(Box::new(decoded))
        }
        ExprKind::Let(let_expr) => {
            let mut decoded = (**let_expr).clone();
            decoded.bindings = decoded
                .bindings
                .iter()
                .map(|(name, body)| (decode_expanded_expr(name), decode_expanded_expr(body)))
                .collect();
            decoded.body_expr = decode_expanded_expr(&decoded.body_expr);
            ExprKind::Let(Box::new(decoded))
        }
        ExprKind::Define(def) => {
            let mut decoded = (**def).clone();
            decoded.name = decode_expanded_expr(&decoded.name);
            decoded.body = decode_expanded_expr(&decoded.body);
            ExprKind::Define(Box::new(decoded))
        }
        ExprKind::LambdaFunction(lambda) => {
            let mut decoded = (**lambda).clone();
            decoded.args = decoded.args.iter().map(decode_expanded_expr).collect();
            decoded.body = decode_expanded_expr(&decoded.body);
            ExprKind::LambdaFunction(Box::new(decoded))
        }
        ExprKind::Begin(begin) => {
            let mut decoded = (**begin).clone();
            decoded.exprs = decoded.exprs.iter().map(decode_expanded_expr).collect();
            ExprKind::Begin(Box::new(decoded))
        }
        ExprKind::Return(ret) => {
            let mut decoded = (**ret).clone();
            decoded.expr = decode_expanded_expr(&decoded.expr);
            ExprKind::Return(Box::new(decoded))
        }
        ExprKind::Quote(quote) => decode_quoted_expr(&quote.expr),
        ExprKind::Macro(_) | ExprKind::SyntaxRules(_) | ExprKind::Require(_) => value.clone(),
        ExprKind::Set(set) => {
            let mut decoded = (**set).clone();
            decoded.variable = decode_expanded_expr(&decoded.variable);
            decoded.expr = decode_expanded_expr(&decoded.expr);
            ExprKind::Set(Box::new(decoded))
        }
        ExprKind::List(list) => {
            let mut decoded = list.clone();
            decoded.args = decoded.args.iter().map(decode_expanded_expr).collect();
            if decoded
                .args
                .first()
                .and_then(|head| expr_name(head).ok())
                .as_deref()
                .is_some_and(|name| matches!(name, "#%prim.list" | "list"))
            {
                decoded.args = decoded.args.iter().skip(1).cloned().collect();
            }
            ExprKind::List(decoded)
        }
        ExprKind::Vector(vector) => {
            let mut decoded = vector.clone();
            decoded.args = decoded.args.iter().map(decode_expanded_expr).collect();
            ExprKind::Vector(decoded)
        }
    }
}

fn decode_quoted_expr(value: &ExprKind) -> ExprKind {
    match value {
        ExprKind::Atom(_) => value.clone(),
        ExprKind::List(list) => {
            let mut decoded = list.clone();
            decoded.args = decoded.args.iter().map(decode_quoted_expr).collect();
            ExprKind::List(decoded)
        }
        ExprKind::Vector(vector) => {
            let mut decoded = vector.clone();
            decoded.args = decoded.args.iter().map(decode_quoted_expr).collect();
            ExprKind::Vector(decoded)
        }
        other => decode_expanded_expr(other),
    }
}

fn remap_expanded_span(span: Span, offset_map: &[u32]) -> Span {
    let start = span.start as usize;
    let end = span.end as usize;
    if start >= offset_map.len() || end >= offset_map.len() {
        return span;
    }
    Span::new(offset_map[start], offset_map[end], span.source_id)
}

fn remap_expanded_source_spans(value: ExprKind, offset_map: &[u32]) -> ExprKind {
    match value {
        ExprKind::Atom(mut atom) => {
            atom.syn.span = remap_expanded_span(atom.syn.span, offset_map);
            ExprKind::Atom(atom)
        }
        ExprKind::If(if_expr) => {
            let mut shifted = *if_expr;
            shifted.location.span = remap_expanded_span(shifted.location.span, offset_map);
            shifted.test_expr = remap_expanded_source_spans(shifted.test_expr, offset_map);
            shifted.then_expr = remap_expanded_source_spans(shifted.then_expr, offset_map);
            shifted.else_expr = remap_expanded_source_spans(shifted.else_expr, offset_map);
            ExprKind::If(Box::new(shifted))
        }
        ExprKind::Let(let_expr) => {
            let mut shifted = *let_expr;
            shifted.location.span = remap_expanded_span(shifted.location.span, offset_map);
            shifted.bindings = shifted
                .bindings
                .into_iter()
                .map(|(name, body)| {
                    (
                        remap_expanded_source_spans(name, offset_map),
                        remap_expanded_source_spans(body, offset_map),
                    )
                })
                .collect();
            shifted.body_expr = remap_expanded_source_spans(shifted.body_expr, offset_map);
            ExprKind::Let(Box::new(shifted))
        }
        ExprKind::Define(def) => {
            let mut shifted = *def;
            shifted.location.span = remap_expanded_span(shifted.location.span, offset_map);
            shifted.name = remap_expanded_source_spans(shifted.name, offset_map);
            shifted.body = remap_expanded_source_spans(shifted.body, offset_map);
            ExprKind::Define(Box::new(shifted))
        }
        ExprKind::LambdaFunction(lambda) => {
            let mut shifted = *lambda;
            shifted.location.span = remap_expanded_span(shifted.location.span, offset_map);
            shifted.args = shifted
                .args
                .into_iter()
                .map(|arg| remap_expanded_source_spans(arg, offset_map))
                .collect();
            shifted.body = remap_expanded_source_spans(shifted.body, offset_map);
            ExprKind::LambdaFunction(Box::new(shifted))
        }
        ExprKind::Begin(begin) => {
            let mut shifted = *begin;
            shifted.location.span = remap_expanded_span(shifted.location.span, offset_map);
            shifted.exprs = shifted
                .exprs
                .into_iter()
                .map(|expr| remap_expanded_source_spans(expr, offset_map))
                .collect();
            ExprKind::Begin(Box::new(shifted))
        }
        ExprKind::Return(ret) => {
            let mut shifted = *ret;
            shifted.location.span = remap_expanded_span(shifted.location.span, offset_map);
            shifted.expr = remap_expanded_source_spans(shifted.expr, offset_map);
            ExprKind::Return(Box::new(shifted))
        }
        ExprKind::Quote(quote) => {
            let mut shifted = *quote;
            shifted.location.span = remap_expanded_span(shifted.location.span, offset_map);
            shifted.expr = remap_expanded_source_spans(shifted.expr, offset_map);
            ExprKind::Quote(Box::new(shifted))
        }
        ExprKind::Macro(macro_expr) => {
            let mut shifted = *macro_expr;
            shifted.location.span = remap_expanded_span(shifted.location.span, offset_map);
            ExprKind::Macro(Box::new(shifted))
        }
        ExprKind::SyntaxRules(rules) => {
            let mut shifted = *rules;
            shifted.location.span = remap_expanded_span(shifted.location.span, offset_map);
            ExprKind::SyntaxRules(Box::new(shifted))
        }
        ExprKind::List(mut list) => {
            list.location = remap_expanded_span(list.location, offset_map);
            list.args = list
                .args
                .into_iter()
                .map(|expr| remap_expanded_source_spans(expr, offset_map))
                .collect();
            ExprKind::List(list)
        }
        ExprKind::Set(set_expr) => {
            let mut shifted = *set_expr;
            shifted.location.span = remap_expanded_span(shifted.location.span, offset_map);
            shifted.variable = remap_expanded_source_spans(shifted.variable, offset_map);
            shifted.expr = remap_expanded_source_spans(shifted.expr, offset_map);
            ExprKind::Set(Box::new(shifted))
        }
        ExprKind::Require(require_expr) => {
            let mut shifted = *require_expr;
            shifted.location.span = remap_expanded_span(shifted.location.span, offset_map);
            ExprKind::Require(Box::new(shifted))
        }
        ExprKind::Vector(mut vector) => {
            vector.span = remap_expanded_span(vector.span, offset_map);
            vector.args = vector
                .args
                .into_iter()
                .map(|expr| remap_expanded_source_spans(expr, offset_map))
                .collect();
            ExprKind::Vector(vector)
        }
    }
}

#[derive(Clone, Debug)]
enum ExpandedHelper {
    Value(ExprKind),
    Function { params: Vec<String>, body: ExprKind },
}

type ExpandedHelperMap = BTreeMap<String, ExpandedHelper>;

#[derive(Clone, Debug)]
struct ExpandedModelClause {
    items: Vec<ExprKind>,
    helpers: ExpandedHelperMap,
    component: Option<ComponentClause>,
    span: Option<SourceSpan>,
}

impl ExpandedModelClause {
    #[allow(dead_code)] // consumed by define-component parsing in T2
    fn with_component(mut self, component: ComponentClause) -> Self {
        self.component = Some(component);
        self
    }
}

#[derive(Clone, Debug)]
enum PendingRelationOperand {
    ParameterKey(String),
    Number(f64),
    Expr {
        op: CoreRelationExprOp,
        args: Vec<PendingRelationOperand>,
    },
}

#[derive(Clone, Debug)]
struct PendingRelationConstraint {
    operator: CoreRelationOperator,
    left: PendingRelationOperand,
    right: PendingRelationOperand,
}

fn parse_expanded_program(forms: &[ExprKind]) -> CoreResult<CoreProgram> {
    let (root, helpers) = collect_expanded_model_context(forms).ok_or_else(|| {
        CompilerError::new(
            CompilerErrorKind::Parse,
            "Steel source must evaluate to `(model ...)` or bind `model-root` to one.",
        )
    })?;
    parse_expanded_model(&root, &helpers)
}

fn collect_expanded_model_context(forms: &[ExprKind]) -> Option<(ExprKind, ExpandedHelperMap)> {
    let mut helpers = ExpandedHelperMap::new();
    let mut candidate = None;
    for form in forms {
        collect_expanded_context_in_expr(form, &mut helpers, &mut candidate);
    }
    candidate
}

fn collect_expanded_context_in_expr(
    expr: &ExprKind,
    helpers: &mut ExpandedHelperMap,
    candidate: &mut Option<(ExprKind, ExpandedHelperMap)>,
) {
    if is_model_expr(expr) {
        *candidate = Some((expr.clone(), helpers.clone()));
        return;
    }

    match expr {
        ExprKind::Define(def) => {
            if expr_name(&def.name)
                .map(|name| name == "model-root")
                .unwrap_or(false)
            {
                *candidate = Some((def.body.clone(), helpers.clone()));
            } else if let Some((name, helper)) = parse_expanded_helper(def) {
                helpers.insert(name, helper);
            }
            collect_expanded_context_in_expr(&def.body, helpers, candidate);
        }
        ExprKind::Begin(begin) => {
            for item in &begin.exprs {
                collect_expanded_context_in_expr(item, helpers, candidate);
            }
        }
        ExprKind::Let(let_expr) => {
            collect_expanded_context_in_expr(&let_expr.body_expr, helpers, candidate)
        }
        _ => {}
    }
}

fn parse_expanded_helper(def: &Define) -> Option<(String, ExpandedHelper)> {
    let name = expr_identifier(&def.name)?;
    match &def.body {
        ExprKind::LambdaFunction(lambda) if !lambda.rest && !lambda.kwargs => Some((
            name,
            ExpandedHelper::Function {
                params: lambda
                    .args
                    .iter()
                    .map(expr_identifier)
                    .collect::<Option<Vec<_>>>()?,
                body: lambda.body.clone(),
            },
        )),
        body if is_supported_helper_value(body) => {
            Some((name, ExpandedHelper::Value(body.clone())))
        }
        _ => None,
    }
}

fn is_supported_helper_value(value: &ExprKind) -> bool {
    match value {
        ExprKind::Atom(_)
        | ExprKind::Quote(_)
        | ExprKind::If(_)
        | ExprKind::Let(_)
        | ExprKind::Begin(_) => true,
        ExprKind::List(list) => list
            .args
            .first()
            .and_then(|head| expr_name(head).ok())
            .map(|name| name != "%proto-hash-get%")
            .unwrap_or(true),
        ExprKind::Vector(_) => true,
        _ => false,
    }
}

fn expand_helper_value_expr(
    value: &ExprKind,
    helpers: &ExpandedHelperMap,
    helper_stack: &BTreeSet<String>,
) -> CoreResult<ExprKind> {
    let Some(name) = expr_identifier(value) else {
        return Ok(value.clone());
    };
    let Some(ExpandedHelper::Value(helper_expr)) = helpers.get(&name) else {
        return Ok(value.clone());
    };
    if helper_stack.contains(&name) {
        return Err(CompilerError::new(
            CompilerErrorKind::UnsupportedFeature,
            format!(
                "Recursive helper value `{}` is not supported by expanded AST compile.",
                name
            ),
        ));
    }
    let mut next_stack = helper_stack.clone();
    next_stack.insert(name);
    expand_helper_value_expr(helper_expr, helpers, &next_stack)
}

fn is_model_expr(expr: &ExprKind) -> bool {
    matches!(
        expr,
        ExprKind::List(list)
            if list
                .args
                .first()
                .and_then(|item| expr_name(item).ok())
                .as_deref()
                == Some("model")
    )
}

fn expr_list_head_is(items: &[ExprKind], expected: &str) -> bool {
    items.first().and_then(expr_head_name).as_deref() == Some(expected)
}

#[doc(hidden)]
pub fn expr_head_name(value: &ExprKind) -> Option<String> {
    match value {
        ExprKind::Atom(atom) => match &atom.syn.ty {
            TokenType::Begin => Some("begin".to_string()),
            TokenType::Define => Some("define".to_string()),
            TokenType::DefineSyntax => Some("define-syntax".to_string()),
            TokenType::If => Some("if".to_string()),
            TokenType::Lambda => Some("lambda".to_string()),
            TokenType::Let => Some("let".to_string()),
            TokenType::Quote => Some("quote".to_string()),
            TokenType::Require => Some("require".to_string()),
            TokenType::Set => Some("set!".to_string()),
            TokenType::SyntaxRules => Some("syntax-rules".to_string()),
            _ => expr_name(value).ok(),
        },
        _ => expr_name(value).ok(),
    }
}

fn parse_expanded_model(value: &ExprKind, helpers: &ExpandedHelperMap) -> CoreResult<CoreProgram> {
    let forms = expr_list_items(value, "model root")?;
    let head = expr_name(forms.first().ok_or_else(|| {
        CompilerError::new(
            CompilerErrorKind::Parse,
            "Steel source returned an empty list.",
        )
    })?)?;
    if head != "model" {
        return Err(CompilerError::new(
            CompilerErrorKind::TypeMismatch,
            "Steel source must evaluate to `(model ...)` or bind `model-root` to one.",
        ));
    }

    let mut metadata = BTreeMap::new();
    let mut params = Vec::new();
    let mut pending_relations = Vec::new();
    let mut next_param = 1u64;
    let mut next_part = 1u64;
    let mut next_node = 1u64;
    let mut analyses = Vec::new();
    let mut feature_decls = BTreeMap::new();
    let mut verify_clauses = Vec::new();
    let mut selector_tags = Vec::new();
    let mut preview_views = Vec::new();
    let mut next_analysis = 1u64;
    let mut next_analysis_clause = 1u64;

    let clauses = collect_expanded_model_clauses(&forms[1..], helpers)?;
    let mut raw_parts = Vec::new();

    for clause_form in clauses {
        let clause =
            expr_name(clause_form.items.first().ok_or_else(|| {
                CompilerError::new(CompilerErrorKind::Parse, "Empty model clause.")
            })?)?;
        match clause.as_str() {
            "params" => {
                let (mut parsed_params, mut parsed_relations) = parse_expanded_params_clause(
                    &clause_form.items,
                    &mut next_param,
                    &clause_form.helpers,
                )?;
                params.append(&mut parsed_params);
                pending_relations.append(&mut parsed_relations);
            }
            "verify" => verify_clauses.push(parse_expanded_verify_clause(&clause_form.items)?),
            "tag-vertex" | "tag-face" | "tag-edge" | "tag-edges" => {
                selector_tags.push(parse_expanded_selector_tag_decl(&clause_form.items)?)
            }
            "view" => preview_views.push(parse_expanded_preview_view_decl(&clause_form.items)?),
            "analysis" => analyses.push(parse_expanded_analysis_decl(
                &clause_form.items,
                clause_form.span,
                &mut next_analysis,
                &mut next_analysis_clause,
            )?),
            "part" | "feature" => raw_parts.push(clause_form),
            "meta" => {
                let (key, value) = parse_expanded_meta_clause(&clause_form.items)?;
                insert_model_metadata(&mut metadata, key, value)?;
            }
            "map" | "range" => return Err(model_level_sequence_form_error(&clause)),
            other => {
                return Err(CompilerError::new(
                    CompilerErrorKind::UnsupportedFeature,
                    format!("Unsupported top-level model clause `{}`.", other),
                ))
            }
        }
    }

    if raw_parts.is_empty() {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            "Steel model needs at least one `(part ...)` clause.",
        ));
    }

    let param_ids = params
        .iter()
        .map(|param| (param.key.clone(), param.id))
        .collect::<BTreeMap<_, _>>();
    let mut constraints = resolve_relation_constraints(&mut params, pending_relations)?;
    constraints.verify_clauses = verify_clauses;
    let mut parts = Vec::new();
    let mut part_components: BTreeMap<String, ComponentClause> = BTreeMap::new();
    for part_clause in &raw_parts {
        let clause_name =
            expr_name(part_clause.items.first().ok_or_else(|| {
                CompilerError::new(CompilerErrorKind::Parse, "Empty model clause.")
            })?)?;
        match clause_name.as_str() {
            "part" => {
                let part = parse_expanded_part_decl(
                    &part_clause.items,
                    &mut next_part,
                    &mut next_node,
                    &param_ids,
                    &part_clause.helpers,
                )?;
                if let Some(component) = &part_clause.component {
                    part_components.insert(part.key.clone(), component.clone());
                }
                parts.push(part);
            }
            "feature" => {
                let (part, decl) = parse_expanded_feature_decl(
                    &part_clause.items,
                    &mut next_part,
                    &mut next_node,
                    &param_ids,
                    &part_clause.helpers,
                )?;
                if let Some(component) = &part_clause.component {
                    part_components.insert(part.key.clone(), component.clone());
                }
                feature_decls.insert(part.key.clone(), decl);
                parts.push(part);
            }
            _ => {
                return Err(CompilerError::new(
                    CompilerErrorKind::UnsupportedFeature,
                    format!("Unsupported top-level model clause `{}`.", clause_name),
                ))
            }
        }
    }

    if parts.is_empty() {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            "Steel model needs at least one `(part ...)` clause.",
        ));
    }

    // Component clause tagging (role + spelling) stays on the parse-layer clauses;
    // emit derives part/feature spelling from per-program feature_decls. No global state.
    let _ = part_components;

    Ok(CoreProgram::new(ProgramId::new(1), params, parts)
        .with_metadata(metadata)
        .with_analyses(analyses)
        .with_feature_decls(feature_decls)
        .with_selector_tags(selector_tags)
        .with_preview_views(preview_views)
        .with_constraints(constraints))
}

fn parse_expanded_meta_clause(items: &[ExprKind]) -> CoreResult<(String, CoreMetadataValue)> {
    if items.len() != 3 {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            "`meta` expects exactly one key and one literal value.",
        ));
    }
    let key = normalize_keyword(&expr_value_symbol_or_text(&items[1], "meta key")?);
    let value = match &items[2] {
        ExprKind::Atom(atom) => match &atom.syn.ty {
            TokenType::BooleanLiteral(value) => CoreMetadataValue::Boolean(*value),
            TokenType::Number(_) => {
                CoreMetadataValue::Number(expr_number_value(&items[2], "meta value")?)
            }
            TokenType::StringLiteral(value) => CoreMetadataValue::Text(value.to_string()),
            TokenType::Identifier(value) | TokenType::Keyword(value) => {
                let value = value.to_string();
                if let Some((number, _)) = parse_numeric_text_with_optional_unit(&value) {
                    CoreMetadataValue::Number(number)
                } else if value == "true" {
                    CoreMetadataValue::Boolean(true)
                } else if value == "false" {
                    CoreMetadataValue::Boolean(false)
                } else {
                    CoreMetadataValue::Symbol(normalize_keyword(&value))
                }
            }
            other => {
                return Err(CompilerError::new(
                    CompilerErrorKind::TypeMismatch,
                    format!("meta value must be a literal, received {:?}.", other),
                ))
            }
        },
        other => {
            return Err(CompilerError::new(
                CompilerErrorKind::TypeMismatch,
                format!("meta value must be a literal, received {:?}.", other),
            ))
        }
    };
    Ok((key, value))
}

fn insert_model_metadata(
    metadata: &mut BTreeMap<String, CoreMetadataValue>,
    key: String,
    value: CoreMetadataValue,
) -> CoreResult<()> {
    if metadata.insert(key.clone(), value).is_some() {
        return Err(CompilerError::new(
            CompilerErrorKind::Resolve,
            format!("Duplicate model metadata key `{key}`."),
        ));
    }
    Ok(())
}

fn parse_expanded_verify_clause(items: &[ExprKind]) -> CoreResult<CoreVerifyClause> {
    let mut sections = BTreeMap::new();
    let mut keyword_when: Option<&ExprKind> = None;
    let mut idx = 1;
    while idx < items.len() {
        let value = &items[idx];
        if let Some(keyword) = expr_name(value)
            .ok()
            .map(|name| normalize_keyword(&name))
            .and_then(|name| name.strip_prefix(':').map(str::to_string))
        {
            if keyword == "when" {
                let expr = items.get(idx + 1).ok_or_else(|| {
                    CompilerError::new(
                        CompilerErrorKind::Parse,
                        "Verify `:when` keyword expects a condition expression.",
                    )
                })?;
                if keyword_when.is_some() || sections.contains_key("when") {
                    return Err(CompilerError::new(
                        CompilerErrorKind::Parse,
                        "Duplicate verify section `when`.",
                    ));
                }
                keyword_when = Some(expr);
                idx += 2;
                continue;
            }
            return Err(CompilerError::new(
                CompilerErrorKind::Parse,
                format!("Unknown verify keyword `:{keyword}`."),
            ));
        }
        let section_items = expr_list_items(value, "verify section")?;
        let name = expr_name(section_items.first().ok_or_else(|| {
            CompilerError::new(CompilerErrorKind::Parse, "Verify section is empty.")
        })?)?;
        if !matches!(
            name.as_str(),
            "tag" | "intent" | "severity" | "when" | "metric" | "expect"
        ) {
            return Err(CompilerError::new(
                CompilerErrorKind::Parse,
                format!("Unknown verify section `{name}`."),
            ));
        }
        if (name == "when" && keyword_when.is_some())
            || sections.insert(name.clone(), value).is_some()
        {
            return Err(CompilerError::new(
                CompilerErrorKind::Parse,
                format!("Duplicate verify section `{name}`."),
            ));
        }
        idx += 1;
    }
    let required = |name: &str| {
        sections.get(name).copied().ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Parse,
                format!("Verify clause requires `({name} ...)`."),
            )
        })
    };
    let when = if let Some(expr) = keyword_when {
        Some(CoreVerifySection {
            items: vec![parse_expanded_verify_value(expr)?],
        })
    } else {
        sections
            .get("when")
            .map(|value| parse_expanded_verify_section(value, "when"))
            .transpose()?
    };
    Ok(CoreVerifyClause {
        tag: parse_expanded_verify_section(required("tag")?, "tag")?,
        intent: sections
            .get("intent")
            .map(|value| parse_expanded_verify_section(value, "intent"))
            .transpose()?,
        severity: sections
            .get("severity")
            .map(|value| parse_expanded_verify_section(value, "severity"))
            .transpose()?,
        when,
        metric: parse_expanded_verify_section(required("metric")?, "metric")?,
        expect: parse_expanded_verify_section(required("expect")?, "expect")?,
    })
}

fn parse_expanded_selector_tag_decl(items: &[ExprKind]) -> CoreResult<CoreSelectorTagDecl> {
    if items.len() < 5 {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            "`tag-vertex`/`tag-face`/`tag-edges` expects a name, selector keyword/value, and target shape.",
        ));
    }
    let clause = expr_name(items.first().ok_or_else(|| {
        CompilerError::new(CompilerErrorKind::Parse, "Empty selector tag clause.")
    })?)?;
    let name = expr_value_symbol_or_text(&items[1], "selector tag name")?;
    let keyword = expr_name(&items[2])
        .ok()
        .map(|name| normalize_keyword(&name))
        .ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Parse,
                "Selector tag keyword must be `:vertex`, `:face`, `:faces`, `:edge`, or `:edges`.",
            )
        })?;
    let kind = match (clause.as_str(), keyword.as_str()) {
        ("tag-vertex", ":vertex") => CoreSelectorTagKind::Vertex,
        ("tag-face", ":face" | ":faces") => CoreSelectorTagKind::Face,
        ("tag-edge" | "tag-edges", ":edge" | ":edges") => CoreSelectorTagKind::Edge,
        ("tag-vertex", _) => {
            return Err(CompilerError::new(
                CompilerErrorKind::Parse,
                "`tag-vertex` requires `:vertex`.",
            ))
        }
        ("tag-face", _) => {
            return Err(CompilerError::new(
                CompilerErrorKind::Parse,
                "`tag-face` requires `:face` or `:faces`.",
            ))
        }
        ("tag-edge" | "tag-edges", _) => {
            return Err(CompilerError::new(
                CompilerErrorKind::Parse,
                "`tag-edge`/`tag-edges` requires `:edge` or `:edges`.",
            ))
        }
        _ => CoreSelectorTagKind::Face,
    };
    Ok(CoreSelectorTagDecl {
        name,
        kind,
        authored_selector: expr_value_symbol_or_text(&items[3], "selector tag selector")?,
        target: expr_value_symbol_or_text(&items[4], "selector tag target")?,
    })
}

fn parse_expanded_preview_view_decl(items: &[ExprKind]) -> CoreResult<CorePreviewViewDecl> {
    if items.len() < 3 {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            "`view` expects a name and at least one `(offset-part ...)` item.",
        ));
    }
    let name = expr_value_symbol_or_text(&items[1], "view name")?;
    let mut part_offsets = Vec::new();
    for item in items.iter().skip(2) {
        let offset_items = expr_list_items(item, "view item")?;
        let clause =
            expr_name(offset_items.first().ok_or_else(|| {
                CompilerError::new(CompilerErrorKind::Parse, "Empty view item.")
            })?)?;
        if clause != "offset-part" || offset_items.len() != 5 {
            return Err(CompilerError::new(
                CompilerErrorKind::Parse,
                "`view` items must be `(offset-part <part> dx dy dz)`.",
            ));
        }
        part_offsets.push(CorePreviewPartOffset {
            part_key: expr_value_symbol_or_text(&offset_items[1], "offset-part part")?,
            dx: expr_number_value(&offset_items[2], "offset-part dx")?,
            dy: expr_number_value(&offset_items[3], "offset-part dy")?,
            dz: expr_number_value(&offset_items[4], "offset-part dz")?,
        });
    }
    Ok(CorePreviewViewDecl { name, part_offsets })
}

fn parse_expanded_verify_section(
    value: &ExprKind,
    expected: &str,
) -> CoreResult<CoreVerifySection> {
    let items = expr_list_items(value, "verify section")?;
    let name = expr_name(items.first().ok_or_else(|| {
        CompilerError::new(
            CompilerErrorKind::Parse,
            format!("Verify `{expected}` section is empty."),
        )
    })?)?;
    if name != expected {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            format!("Verify clause expected `({expected} ...)`, found `({name} ...)`."),
        ));
    }

    Ok(CoreVerifySection {
        items: items[1..]
            .iter()
            .map(parse_expanded_verify_value)
            .collect::<CoreResult<Vec<_>>>()?,
    })
}

fn parse_expanded_verify_value(value: &ExprKind) -> CoreResult<CoreVerifyValue> {
    match value {
        ExprKind::List(_) | ExprKind::Vector(_) => Ok(CoreVerifyValue::List(
            expr_list_items(value, "verify list")?
                .iter()
                .map(parse_expanded_verify_value)
                .collect::<CoreResult<Vec<_>>>()?,
        )),
        ExprKind::Atom(atom) => match &atom.syn.ty {
            TokenType::Identifier(name) | TokenType::Keyword(name) => {
                Ok(CoreVerifyValue::Symbol(name.to_string()))
            }
            TokenType::StringLiteral(text) => Ok(CoreVerifyValue::Text(text.to_string())),
            TokenType::Number(number) => number.resolve().to_string().parse::<f64>().map_or_else(
                |_| {
                    Err(CompilerError::new(
                        CompilerErrorKind::TypeMismatch,
                        format!("verify value expected a number, received {:?}", atom.syn.ty),
                    ))
                },
                |parsed| Ok(CoreVerifyValue::Number(parsed)),
            ),
            TokenType::BooleanLiteral(flag) => Ok(CoreVerifyValue::Boolean(*flag)),
            other => Err(CompilerError::new(
                CompilerErrorKind::TypeMismatch,
                format!(
                    "verify value expected literal or list, received {:?}",
                    other
                ),
            )),
        },
        other => Err(CompilerError::new(
            CompilerErrorKind::TypeMismatch,
            format!(
                "verify value expected literal or list, received {:?}",
                other
            ),
        )),
    }
}

fn parse_expanded_params_clause(
    items: &[ExprKind],
    next_param: &mut u64,
    helpers: &ExpandedHelperMap,
) -> CoreResult<(Vec<CoreParameter>, Vec<PendingRelationConstraint>)> {
    let mut params = Vec::new();
    let mut relations = Vec::new();
    let mut index = 1usize;
    while index < items.len() {
        let clause_name = expr_name(&items[index])
            .ok()
            .map(|name| normalize_keyword(&name));
        if clause_name.as_deref() == Some(":relations") {
            let relation_values = expr_list_items(
                items.get(index + 1).ok_or_else(|| {
                    CompilerError::new(
                        CompilerErrorKind::Parse,
                        "`:relations` missing value in params clause.",
                    )
                })?,
                "param relations",
            )?;
            for relation in relation_values {
                relations.push(parse_expanded_relation_constraint(&relation)?);
            }
            index += 2;
            continue;
        }

        let decl = items.get(index).ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Parse,
                "Param declaration missing in params clause.",
            )
        })?;
        params.push(parse_expanded_param_decl(decl, next_param, helpers)?);
        index += 1;
    }
    Ok((params, relations))
}

fn parse_expanded_relation_constraint(value: &ExprKind) -> CoreResult<PendingRelationConstraint> {
    let items = expr_list_items(value, "relation constraint")?;
    if items.len() != 3 {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            "Relation constraint must be `(< a b)`, `(<= a b)`, `(> a b)`, or `(>= a b)`.",
        ));
    }
    let operator_name = expr_name(&items[0]).unwrap_or_else(|_| items[0].to_string());
    let operator = parse_relation_operator_from_symbol(operator_name.trim())?;
    Ok(PendingRelationConstraint {
        operator,
        left: parse_expanded_relation_operand(&items[1])?,
        right: parse_expanded_relation_operand(&items[2])?,
    })
}

fn parse_relation_expr_op(symbol: &str, arg_count: usize) -> CoreResult<CoreRelationExprOp> {
    let op = match symbol {
        "+" => CoreRelationExprOp::Add,
        "-" => CoreRelationExprOp::Sub,
        "*" => CoreRelationExprOp::Mul,
        "/" => CoreRelationExprOp::Div,
        "min" => CoreRelationExprOp::Min,
        "max" => CoreRelationExprOp::Max,
        "abs" => CoreRelationExprOp::Abs,
        "sqrt" => CoreRelationExprOp::Sqrt,
        other => {
            return Err(CompilerError::new(
                CompilerErrorKind::UnsupportedFeature,
                format!(
                    "Unsupported relation expression operator `{}`. Supported: +, -, *, /, min, max, abs, sqrt.",
                    other
                ),
            ));
        }
    };
    let valid_arity = match op {
        CoreRelationExprOp::Add
        | CoreRelationExprOp::Sub
        | CoreRelationExprOp::Mul
        | CoreRelationExprOp::Min
        | CoreRelationExprOp::Max => arg_count >= 1,
        CoreRelationExprOp::Div => arg_count >= 2,
        CoreRelationExprOp::Abs | CoreRelationExprOp::Sqrt => arg_count == 1,
    };
    if !valid_arity {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            format!(
                "Relation operator `{}` received invalid operand count {}.",
                op.as_str(),
                arg_count
            ),
        ));
    }
    Ok(op)
}

fn parse_expanded_relation_operand(value: &ExprKind) -> CoreResult<PendingRelationOperand> {
    if expr_numeric_literal(value).is_some() {
        return Ok(PendingRelationOperand::Number(expr_number_value(
            value,
            "relation operand",
        )?));
    }
    if let ExprKind::List(list) = value {
        let head = list.args.first().ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Parse,
                "Relation expression cannot be empty.",
            )
        })?;
        let op_name = expr_name(head)?;
        let op = parse_relation_expr_op(op_name.trim(), list.args.len().saturating_sub(1))?;
        let args = list
            .args
            .iter()
            .skip(1)
            .map(parse_expanded_relation_operand)
            .collect::<CoreResult<Vec<_>>>()?;
        return Ok(PendingRelationOperand::Expr { op, args });
    }
    Ok(PendingRelationOperand::ParameterKey(
        expr_value_symbol_or_text(value, "relation operand")?,
    ))
}

fn parse_relation_operator_from_symbol(symbol: &str) -> CoreResult<CoreRelationOperator> {
    match symbol {
        "<" => Ok(CoreRelationOperator::LessThan),
        "<=" => Ok(CoreRelationOperator::LessThanOrEqual),
        ">" => Ok(CoreRelationOperator::GreaterThan),
        ">=" => Ok(CoreRelationOperator::GreaterThanOrEqual),
        other => Err(CompilerError::new(
            CompilerErrorKind::UnsupportedFeature,
            format!(
                "Unsupported relation operator `{}`. Supported: <, <=, >, >=.",
                other
            ),
        )),
    }
}

fn resolve_relation_constraints(
    params: &mut [CoreParameter],
    pending_relations: Vec<PendingRelationConstraint>,
) -> CoreResult<CoreProgramConstraints> {
    let param_ids = params
        .iter()
        .map(|param| (param.key.clone(), param.id))
        .collect::<BTreeMap<_, _>>();
    let mut relations = Vec::new();

    for pending in pending_relations {
        let relation = CoreRelationConstraint {
            operator: pending.operator,
            left: resolve_relation_operand(&pending.left, &param_ids)?,
            right: resolve_relation_operand(&pending.right, &param_ids)?,
        };
        for param in params.iter_mut() {
            if relation_uses_param(&relation, param.id) {
                param.constraints.relations.push(relation.clone());
            }
        }
        relations.push(relation);
    }

    Ok(CoreProgramConstraints {
        relations,
        verify_clauses: Vec::new(),
    })
}

fn resolve_relation_operand(
    operand: &PendingRelationOperand,
    param_ids: &BTreeMap<String, ParamId>,
) -> CoreResult<CoreRelationOperand> {
    match operand {
        PendingRelationOperand::Number(value) => Ok(CoreRelationOperand::Number(*value)),
        PendingRelationOperand::ParameterKey(key) => {
            let param_id = param_ids.get(key).copied().ok_or_else(|| {
                CompilerError::new(
                    CompilerErrorKind::Resolve,
                    format!(
                        "Relation operand `{}` does not match any declared parameter key.",
                        key
                    ),
                )
            })?;
            Ok(CoreRelationOperand::Parameter(param_id))
        }
        PendingRelationOperand::Expr { op, args } => Ok(CoreRelationOperand::Expr {
            op: *op,
            args: args
                .iter()
                .map(|arg| resolve_relation_operand(arg, param_ids))
                .collect::<CoreResult<Vec<_>>>()?,
        }),
    }
}

fn relation_uses_param(relation: &CoreRelationConstraint, param_id: ParamId) -> bool {
    relation.left.uses_param(param_id) || relation.right.uses_param(param_id)
}

fn collect_expanded_model_clauses(
    forms: &[ExprKind],
    helpers: &ExpandedHelperMap,
) -> CoreResult<Vec<ExpandedModelClause>> {
    let mut clauses = Vec::new();
    for form in forms {
        push_expanded_model_clauses(form, helpers, &mut clauses)?;
    }
    Ok(clauses)
}

fn push_expanded_model_clauses(
    form: &ExprKind,
    helpers: &ExpandedHelperMap,
    clauses: &mut Vec<ExpandedModelClause>,
) -> CoreResult<()> {
    match form {
        ExprKind::Begin(begin) => {
            for item in &begin.exprs {
                push_expanded_model_clauses(item, helpers, clauses)?;
            }
        }
        ExprKind::Let(let_expr) => {
            let scoped_helpers = model_let_helpers(let_expr, helpers)?;
            push_expanded_model_clauses(&let_expr.body_expr, &scoped_helpers, clauses)?;
        }
        ExprKind::List(_) | ExprKind::Vector(_) => {
            let items = expr_list_items(form, "model clause")?;
            if let Some(head) = items.first().and_then(expr_head_name) {
                match head.as_str() {
                    "begin" => {
                        for item in items.iter().skip(1) {
                            push_expanded_model_clauses(item, helpers, clauses)?;
                        }
                        return Ok(());
                    }
                    "let" | "let*" if items.len() >= 3 => {
                        let scoped_helpers = model_list_let_helpers(&items[1], helpers)?;
                        for item in items.iter().skip(2) {
                            push_expanded_model_clauses(item, &scoped_helpers, clauses)?;
                        }
                        return Ok(());
                    }
                    "part" => {
                        clauses.push(ExpandedModelClause {
                            items,
                            helpers: helpers.clone(),
                            component: Some(ComponentClause {
                                role: ComponentRole::Output,
                                spelling: "part".to_string(),
                            }),
                            span: expr_source_span(form),
                        });
                        return Ok(());
                    }
                    "feature" => {
                        clauses.push(ExpandedModelClause {
                            items,
                            helpers: helpers.clone(),
                            component: Some(ComponentClause {
                                role: ComponentRole::Output,
                                spelling: "feature".to_string(),
                            }),
                            span: expr_source_span(form),
                        });
                        return Ok(());
                    }
                    _ => {}
                }
            }
            clauses.push(ExpandedModelClause {
                items,
                helpers: helpers.clone(),
                component: None,
                span: expr_source_span(form),
            });
        }
        _ => {
            clauses.push(ExpandedModelClause {
                items: expr_list_items(form, "model clause")?,
                helpers: helpers.clone(),
                component: None,
                span: expr_source_span(form),
            });
        }
    }
    Ok(())
}

fn model_let_helpers(let_expr: &Let, helpers: &ExpandedHelperMap) -> CoreResult<ExpandedHelperMap> {
    let mut scoped_helpers = helpers.clone();
    for (name_expr, value_expr) in &let_expr.bindings {
        let name = expr_value_symbol_or_text(name_expr, "model let binding name")?;
        scoped_helpers.insert(name, ExpandedHelper::Value(value_expr.clone()));
    }
    Ok(scoped_helpers)
}

fn model_list_let_helpers(
    bindings_expr: &ExprKind,
    helpers: &ExpandedHelperMap,
) -> CoreResult<ExpandedHelperMap> {
    let mut scoped_helpers = helpers.clone();
    for binding in expr_list_items(bindings_expr, "model let bindings")? {
        let pair = expr_list_items(&binding, "model let binding")?;
        if pair.len() != 2 {
            return Err(CompilerError::new(
                CompilerErrorKind::Parse,
                "Each model `let` binding must be `(name expr)`.",
            ));
        }
        let name = expr_value_symbol_or_text(&pair[0], "model let binding name")?;
        scoped_helpers.insert(name, ExpandedHelper::Value(pair[1].clone()));
    }
    Ok(scoped_helpers)
}

fn parse_expanded_param_decl(
    value: &ExprKind,
    next_param: &mut u64,
    helpers: &ExpandedHelperMap,
) -> CoreResult<CoreParameter> {
    let items = expr_list_items(value, "param declaration")?;
    let kind_name = expr_name(items.first().ok_or_else(|| {
        CompilerError::new(CompilerErrorKind::Parse, "Empty param declaration.")
    })?)?;
    if items.len() < 3 {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            format!(
                "Param declaration `{}` needs a key and default value.",
                kind_name
            ),
        ));
    }
    let key = expr_value_symbol_or_text(&items[1], "param key")?;
    let default_expr = expand_helper_value_expr(&items[2], helpers, &BTreeSet::new())?;
    let inferred_default_unit = expr_numeric_literal(&default_expr).and_then(|(_, unit)| unit);
    let default_value = match kind_name.as_str() {
        "number" => CoreParameterValue::Number(expr_number_value(&default_expr, "number default")?),
        "toggle" => CoreParameterValue::Boolean(expr_bool_value(&default_expr, "toggle default")?),
        "select" => {
            CoreParameterValue::Choice(expr_value_symbol_or_text(&default_expr, "select default")?)
        }
        "image" => {
            CoreParameterValue::Image(expr_value_symbol_or_text(&default_expr, "image default")?)
        }
        other => {
            return Err(CompilerError::new(
                CompilerErrorKind::UnsupportedFeature,
                format!("Unsupported param kind `{}`.", other),
            ))
        }
    };

    let mut constraints = CoreParameterConstraints::default();
    let mut label = humanize(&key);
    let mut frozen = false;
    if kind_name == "number" {
        constraints.unit = inferred_default_unit.map(str::to_string);
    }

    let mut index = 3usize;
    while index < items.len() {
        let key_name = normalize_keyword(&expr_name(&items[index])?);
        match key_name.as_str() {
            ":label" => {
                label = expr_value_symbol_or_text(
                    items.get(index + 1).ok_or_else(|| {
                        CompilerError::new(CompilerErrorKind::Parse, "`:label` missing value.")
                    })?,
                    "param label",
                )?;
                index += 2;
            }
            ":min" => {
                let value = items.get(index + 1).ok_or_else(|| {
                    CompilerError::new(CompilerErrorKind::Parse, "`:min` missing value.")
                })?;
                constraints.min = Some(expr_number_value(value, "param min")?);
                if constraints.unit.is_none() {
                    constraints.unit =
                        expr_numeric_literal(value).and_then(|(_, unit)| unit.map(str::to_string));
                }
                index += 2;
            }
            ":max" => {
                let value = items.get(index + 1).ok_or_else(|| {
                    CompilerError::new(CompilerErrorKind::Parse, "`:max` missing value.")
                })?;
                constraints.max = Some(expr_number_value(value, "param max")?);
                if constraints.unit.is_none() {
                    constraints.unit =
                        expr_numeric_literal(value).and_then(|(_, unit)| unit.map(str::to_string));
                }
                index += 2;
            }
            ":step" => {
                let value = items.get(index + 1).ok_or_else(|| {
                    CompilerError::new(CompilerErrorKind::Parse, "`:step` missing value.")
                })?;
                constraints.step = Some(expr_number_value(value, "param step")?);
                if constraints.unit.is_none() {
                    constraints.unit =
                        expr_numeric_literal(value).and_then(|(_, unit)| unit.map(str::to_string));
                }
                index += 2;
            }
            ":unit" => {
                constraints.unit = Some(parse_expanded_param_unit(
                    items.get(index + 1).ok_or_else(|| {
                        CompilerError::new(CompilerErrorKind::Parse, "`:unit` missing value.")
                    })?,
                )?);
                index += 2;
            }
            ":frozen" => {
                frozen = expr_bool_value(
                    items.get(index + 1).ok_or_else(|| {
                        CompilerError::new(CompilerErrorKind::Parse, "`:frozen` missing value.")
                    })?,
                    "param frozen",
                )?;
                index += 2;
            }
            ":options" => {
                let option_values = expr_list_items(
                    items.get(index + 1).ok_or_else(|| {
                        CompilerError::new(CompilerErrorKind::Parse, "`:options` missing value.")
                    })?,
                    "select options",
                )?;
                constraints.choices = option_values
                    .iter()
                    .map(parse_expanded_choice)
                    .collect::<CoreResult<Vec<_>>>()?;
                index += 2;
            }
            other => {
                return Err(CompilerError::new(
                    CompilerErrorKind::UnsupportedFeature,
                    format!("Unsupported param option `{}`.", other),
                ))
            }
        }
    }

    let kind = match kind_name.as_str() {
        "number" => CoreParameterKind::Number,
        "toggle" => CoreParameterKind::Boolean,
        "select" => CoreParameterKind::Choice,
        "image" => CoreParameterKind::Image,
        _ => unreachable!(),
    };

    let param = CoreParameter {
        id: ParamId::new(*next_param),
        key,
        label,
        kind,
        default_value,
        frozen,
        constraints,
    };
    *next_param += 1;
    Ok(param)
}

fn parse_expanded_param_unit(value: &ExprKind) -> CoreResult<String> {
    parse_param_unit_name(expr_value_symbol_or_text(value, "param unit")?)
}

fn parse_expanded_choice(value: &ExprKind) -> CoreResult<crate::core_ir::CoreChoice> {
    let items = expr_list_items(value, "select option")?;
    if items.len() != 2 {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            "Select options must be `(label value)` pairs.",
        ));
    }
    Ok(crate::core_ir::CoreChoice {
        label: expr_value_symbol_or_text(&items[0], "option label")?,
        value: if expr_numeric_literal(&items[1]).is_some() {
            CoreParameterValue::Number(expr_number_value(&items[1], "option number")?)
        } else {
            CoreParameterValue::Choice(expr_value_symbol_or_text(&items[1], "option value")?)
        },
    })
}

fn parse_expanded_part_decl(
    items: &[ExprKind],
    next_part: &mut u64,
    next_node: &mut u64,
    param_ids: &BTreeMap<String, ParamId>,
    helpers: &ExpandedHelperMap,
) -> CoreResult<CorePart> {
    if items.len() < 3 {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            "Each `(part ...)` needs an id and expression.",
        ));
    }
    let key = expr_value_symbol_or_text(&items[1], "part id")?;
    let (label, expr_value) = if items.len() >= 4
        && matches!(&items[2], ExprKind::Atom(Atom { syn }) if matches!(syn.ty, TokenType::StringLiteral(_) | TokenType::Identifier(_) | TokenType::Keyword(_)))
    {
        (
            expr_value_symbol_or_text(&items[2], "part label")?,
            &items[3],
        )
    } else {
        (humanize(&key), &items[2])
    };
    let root = parse_expanded_node(
        expr_value,
        next_node,
        param_ids,
        helpers,
        &BTreeMap::new(),
        &BTreeSet::new(),
        &BTreeSet::new(),
    )?;
    let part = CorePart {
        id: PartId::new(*next_part),
        key,
        label,
        root,
    };
    *next_part += 1;
    Ok(part)
}

fn parse_expanded_feature_decl(
    items: &[ExprKind],
    next_part: &mut u64,
    next_node: &mut u64,
    param_ids: &BTreeMap<String, ParamId>,
    helpers: &ExpandedHelperMap,
) -> CoreResult<(CorePart, CoreFeatureDecl)> {
    if items.len() < 5 {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            "Each `(feature ...)` needs an id, `:role`, and expression body.",
        ));
    }

    let key = expr_value_symbol_or_text(&items[1], "feature id")?;
    let mut role = None;
    let mut param_keys = Vec::new();
    let mut body = None;
    let mut index = 2usize;

    while index < items.len() {
        let keyword = expr_name(&items[index])
            .ok()
            .map(|name| normalize_keyword(&name));
        match keyword.as_deref() {
            Some(":role") => {
                role = Some(expr_value_symbol_or_text(
                    items.get(index + 1).ok_or_else(|| {
                        CompilerError::new(
                            CompilerErrorKind::Parse,
                            "`feature :role` missing value.",
                        )
                    })?,
                    "feature role",
                )?);
                index += 2;
            }
            Some(":params") => {
                let values = expr_list_items(
                    items.get(index + 1).ok_or_else(|| {
                        CompilerError::new(
                            CompilerErrorKind::Parse,
                            "`feature :params` missing value list.",
                        )
                    })?,
                    "feature params",
                )?;
                param_keys = values
                    .iter()
                    .map(|value| expr_value_symbol_or_text(value, "feature param key"))
                    .collect::<CoreResult<Vec<_>>>()?;
                index += 2;
            }
            _ => {
                if index != items.len() - 1 {
                    return Err(CompilerError::new(
                        CompilerErrorKind::Parse,
                        "Feature clause expects a single trailing body expression.",
                    ));
                }
                body = Some(&items[index]);
                index += 1;
            }
        }
    }

    let role = role.ok_or_else(|| {
        CompilerError::new(
            CompilerErrorKind::Parse,
            "Feature clause requires `:role` metadata.",
        )
    })?;
    let body = body.ok_or_else(|| {
        CompilerError::new(
            CompilerErrorKind::Parse,
            "Feature clause requires a body expression.",
        )
    })?;
    let root = parse_expanded_node(
        body,
        next_node,
        param_ids,
        helpers,
        &BTreeMap::new(),
        &BTreeSet::new(),
        &BTreeSet::new(),
    )?;
    let part = CorePart {
        id: PartId::new(*next_part),
        key: key.clone(),
        label: humanize(&key),
        root,
    };
    *next_part += 1;
    Ok((
        part,
        CoreFeatureDecl {
            feature_id: key,
            role,
            param_keys,
        },
    ))
}

fn parse_expanded_analysis_decl(
    items: &[ExprKind],
    span: Option<SourceSpan>,
    next_analysis: &mut u64,
    next_clause: &mut u64,
) -> CoreResult<CoreAnalysisDecl> {
    if items.len() < 2 {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            "Each `(analysis ...)` needs a name and at least one clause.",
        ));
    }

    let name = expr_value_symbol_or_text(&items[1], "analysis id")?;
    let mut clauses = Vec::new();
    let mut part = String::new();
    let mut element = String::new();

    for item in items.iter().skip(2) {
        let clause = parse_expanded_analysis_clause(item, next_clause)?;
        match &clause.kind {
            CoreAnalysisClauseKind::LinearStatic { part: clause_part } if part.is_empty() => {
                part = clause_part.clone();
            }
            CoreAnalysisClauseKind::VolumeMesh {
                element: clause_element,
                ..
            } if element.is_empty() => {
                element = clause_element.clone();
            }
            _ => {}
        }
        clauses.push(clause);
    }

    let analysis = CoreAnalysisDecl {
        id: AnalysisId::new(*next_analysis),
        name,
        kind: CoreAnalysisKind::LinearStatic,
        part,
        element,
        clauses,
        span,
    };
    *next_analysis += 1;
    Ok(analysis)
}

fn parse_expanded_analysis_clause(
    value: &ExprKind,
    next_clause: &mut u64,
) -> CoreResult<CoreAnalysisClause> {
    let items = expr_list_items(value, "analysis clause")?;
    let head =
        expr_name(items.first().ok_or_else(|| {
            CompilerError::new(CompilerErrorKind::Parse, "Empty analysis clause.")
        })?)?;
    validate_analysis_clause_name(&head)?;
    let kind = match head.as_str() {
        "linear-static" => CoreAnalysisClauseKind::LinearStatic {
            part: parse_expanded_analysis_keyword_value(&items, ":part", "analysis part")?,
        },
        "question" => CoreAnalysisClauseKind::Question {
            question_id: expr_value_symbol_or_text(
                items.get(1).ok_or_else(|| {
                    CompilerError::new(
                        CompilerErrorKind::Parse,
                        "`question` expects a question id.",
                    )
                })?,
                "analysis question id",
            )?,
            statement: parse_expanded_named_analysis_keyword_value(
                &items,
                ":statement",
                "analysis question statement",
            )?,
            decision: parse_expanded_named_analysis_keyword_value(
                &items,
                ":decision",
                "analysis question decision",
            )?,
            acceptance_metric_ids: parse_expanded_named_analysis_keyword_list(
                &items,
                ":acceptance-metrics",
                "analysis acceptance metrics",
            )?,
        },
        "acceptance-criterion" => CoreAnalysisClauseKind::AcceptanceCriterion {
            metric_id: parse_expanded_analysis_item_id(&items, "acceptance criterion")?,
            field: parse_expanded_named_analysis_keyword_value(
                &items,
                ":field",
                "acceptance field",
            )?,
            comparison: parse_expanded_named_analysis_keyword_value(
                &items,
                ":comparison",
                "acceptance comparison",
            )?,
            limit: parse_expanded_named_analysis_keyword_value(
                &items,
                ":limit",
                "acceptance limit",
            )?,
            unit: parse_expanded_named_analysis_keyword_value(&items, ":unit", "acceptance unit")?,
            requires_convergence: parse_expanded_named_analysis_keyword_bool(
                &items,
                ":requires-convergence",
                "acceptance convergence requirement",
            )?,
        },
        "idealization" => CoreAnalysisClauseKind::Idealization {
            kind: parse_expanded_analysis_item_id(&items, "idealization")?,
            justification: parse_expanded_named_analysis_keyword_value(
                &items,
                ":justification",
                "idealization justification",
            )?,
            accepted_by_user: parse_expanded_named_analysis_keyword_bool(
                &items,
                ":accepted",
                "idealization acceptance",
            )?,
        },
        "evidence" => CoreAnalysisClauseKind::Evidence {
            evidence_id: parse_expanded_analysis_item_id(&items, "evidence")?,
            subject: parse_expanded_named_analysis_keyword_value(
                &items,
                ":subject",
                "evidence subject",
            )?,
            source: parse_expanded_named_analysis_keyword_value(
                &items,
                ":source",
                "evidence source",
            )?,
            authority: parse_expanded_named_analysis_keyword_value(
                &items,
                ":authority",
                "evidence authority",
            )?,
            uncertainty_percent: parse_expanded_named_analysis_keyword_number(
                &items,
                ":uncertainty-percent",
                "evidence uncertainty percent",
            )?,
            decision_critical: parse_expanded_named_analysis_keyword_bool(
                &items,
                ":decision-critical",
                "decision-critical evidence flag",
            )?,
        },
        "input-evidence" => CoreAnalysisClauseKind::InputEvidence {
            input_name: parse_expanded_analysis_item_id(&items, "input evidence")?,
            evidence_id: parse_expanded_named_analysis_keyword_value(
                &items,
                ":evidence",
                "input evidence reference",
            )?,
        },
        "assumption" => CoreAnalysisClauseKind::Assumption {
            assumption_id: parse_expanded_analysis_item_id(&items, "assumption")?,
            category: parse_expanded_named_analysis_keyword_value(
                &items,
                ":category",
                "assumption category",
            )?,
            statement: parse_expanded_named_analysis_keyword_value(
                &items,
                ":statement",
                "assumption statement",
            )?,
            status: parse_expanded_named_analysis_keyword_value(
                &items,
                ":status",
                "assumption status",
            )?,
            evidence_ids: parse_expanded_named_analysis_keyword_list(
                &items,
                ":evidence",
                "assumption evidence",
            )?,
        },
        "validation-evidence" => CoreAnalysisClauseKind::ValidationEvidence {
            validation_id: parse_expanded_analysis_item_id(&items, "validation evidence")?,
            kind: parse_expanded_named_analysis_keyword_value(
                &items,
                ":kind",
                "validation evidence kind",
            )?,
            source: parse_expanded_named_analysis_keyword_value(
                &items,
                ":source",
                "validation evidence source",
            )?,
            result_digest: parse_expanded_named_analysis_keyword_value(
                &items,
                ":result-digest",
                "validation result digest",
            )?,
        },
        "material" => CoreAnalysisClauseKind::Material {
            name: expr_value_symbol_or_text(
                items.get(1).ok_or_else(|| {
                    CompilerError::new(
                        CompilerErrorKind::Parse,
                        "`material` expects a material name.",
                    )
                })?,
                "analysis material name",
            )?,
            young_modulus: parse_expanded_fem_scalar_keyword(
                &items,
                ":young-modulus",
                "material Young's modulus",
            )?,
            poisson_ratio: parse_expanded_fem_scalar_keyword(
                &items,
                ":poisson-ratio",
                "material Poisson ratio",
            )?,
            density: parse_expanded_fem_scalar_keyword(&items, ":density", "material density")?,
            yield_strength: parse_expanded_fem_scalar_keyword(
                &items,
                ":yield-strength",
                "material yield strength",
            )?,
        },
        "volume-mesh" => CoreAnalysisClauseKind::VolumeMesh {
            element: parse_expanded_analysis_keyword_value(&items, ":element", "analysis element")?,
            size: parse_expanded_fem_scalar_keyword(&items, ":size", "volume mesh size")?,
            local_refinements: items
                .iter()
                .filter(|item| {
                    expr_list_items(item, "local refinement")
                        .ok()
                        .and_then(|values| values.first().cloned())
                        .and_then(|head| expr_name(&head).ok())
                        .as_deref()
                        == Some("refine")
                })
                .map(parse_expanded_local_refinement)
                .collect::<CoreResult<Vec<_>>>()?,
        },
        "refine" => {
            let refinement = parse_expanded_local_refinement(value)?;
            CoreAnalysisClauseKind::Refine {
                face_tag: refinement.face_tag,
                size: refinement.size,
            }
        }
        "topology-controls" => CoreAnalysisClauseKind::TopologyControls {
            volume_fraction: parse_expanded_fem_scalar_keyword(
                &items,
                ":volume-fraction",
                "topology volume fraction",
            )?,
            penalty: parse_expanded_fem_scalar_keyword(&items, ":penalty", "topology penalty")?,
            minimum_density: parse_expanded_fem_scalar_keyword(
                &items,
                ":minimum-density",
                "topology minimum density",
            )?,
            filter_radius: parse_expanded_fem_scalar_keyword(
                &items,
                ":filter-radius",
                "topology filter radius",
            )?,
            move_limit: parse_expanded_fem_scalar_keyword(
                &items,
                ":move-limit",
                "topology move limit",
            )?,
            convergence_tolerance: parse_expanded_fem_scalar_keyword(
                &items,
                ":convergence-tolerance",
                "topology convergence tolerance",
            )?,
        },
        "passive-solid" => CoreAnalysisClauseKind::PassiveSolid {
            face_tag: parse_expanded_face_tag_keyword(&items)?,
            depth: parse_expanded_fem_scalar_keyword(&items, ":depth", "passive-solid depth")?,
        },
        "passive-void" => CoreAnalysisClauseKind::PassiveVoid {
            face_tag: parse_expanded_face_tag_keyword(&items)?,
            depth: parse_expanded_fem_scalar_keyword(&items, ":depth", "passive-void depth")?,
        },
        "fixed" => CoreAnalysisClauseKind::Fixed {
            face_tag: parse_expanded_face_tag_keyword(&items)?,
        },
        "prescribed-displacement" => CoreAnalysisClauseKind::PrescribedDisplacement {
            face_tag: parse_expanded_face_tag_keyword(&items)?,
            displacement: parse_expanded_optional_fem_vector_keyword(
                &items,
                ":displacement",
                "prescribed displacement",
            )?,
        },
        "surface-force" => CoreAnalysisClauseKind::SurfaceForce {
            face_tag: parse_expanded_face_tag_keyword(&items)?,
            total: parse_expanded_fem_vector_keyword(&items, ":total", "surface force total")?,
        },
        "traction" => CoreAnalysisClauseKind::Traction {
            face_tag: parse_expanded_face_tag_keyword(&items)?,
            vector: parse_expanded_fem_vector_keyword(&items, ":vector", "traction vector")?,
        },
        "pressure" => CoreAnalysisClauseKind::Pressure {
            face_tag: parse_expanded_face_tag_keyword(&items)?,
            pressure: parse_expanded_fem_scalar_keyword(&items, ":value", "pressure")?,
        },
        "solve" => CoreAnalysisClauseKind::Solve {
            method: parse_expanded_analysis_keyword_value(&items, ":method", "analysis method")?,
        },
        other => {
            return Err(CompilerError::new(
                CompilerErrorKind::UnsupportedFeature,
                format!("Unsupported analysis clause `{}`.", other),
            ))
        }
    };

    let clause = CoreAnalysisClause {
        id: AnalysisClauseId::new(*next_clause),
        kind,
        span: expr_source_span(value),
    };
    *next_clause += 1;
    Ok(clause)
}

fn parse_expanded_analysis_keyword_value(
    items: &[ExprKind],
    keyword: &str,
    label: &str,
) -> CoreResult<String> {
    let mut index = 1usize;
    while index + 1 < items.len() {
        let name = expr_name(&items[index])
            .ok()
            .map(|name| normalize_keyword(&name))
            .unwrap_or_default();
        if name == keyword {
            return expr_value_symbol_or_text(&items[index + 1], label);
        }
        index += 2;
    }
    Ok(String::new())
}

fn parse_fem_scalar_token(token: &str) -> Option<(f64, String)> {
    for unit in ["kg-per-mm3", "kg-per-m3", "MPa", "mm", "N"] {
        if let Some(number) = token.strip_suffix(unit) {
            if !number.is_empty() && number != "+" && number != "-" {
                if let Ok(value) = number.parse::<f64>() {
                    return Some((value, unit.to_string()));
                }
            }
        }
    }
    token
        .parse::<f64>()
        .ok()
        .map(|value| (value, String::new()))
}

fn parse_expanded_fem_scalar(value: &ExprKind, label: &str) -> CoreResult<CoreAnalysisScalarExpr> {
    if let ExprKind::Atom(atom) = value {
        let token = match &atom.syn.ty {
            TokenType::Number(number) => number.resolve().to_string(),
            TokenType::Identifier(name) | TokenType::Keyword(name) => name.to_string(),
            other => {
                return Err(CompilerError::new(
                    CompilerErrorKind::TypeMismatch,
                    format!("{label} expected a FEM scalar, received {other:?}"),
                ))
            }
        };
        if let Some((value, unit)) = parse_fem_scalar_token(&token) {
            return Ok(CoreAnalysisScalarExpr::Literal { value, unit });
        }
        return Ok(CoreAnalysisScalarExpr::Parameter {
            key: token,
            scale: 1.0,
        });
    }
    let items = expr_list_items(value, label)?;
    if items.len() == 2 && expr_name(&items[0]).ok().as_deref() == Some("-") {
        return match parse_expanded_fem_scalar(&items[1], label)? {
            CoreAnalysisScalarExpr::Literal { value, unit } => {
                Ok(CoreAnalysisScalarExpr::Literal {
                    value: -value,
                    unit,
                })
            }
            CoreAnalysisScalarExpr::Parameter { key, scale } => {
                Ok(CoreAnalysisScalarExpr::Parameter { key, scale: -scale })
            }
        };
    }
    Err(CompilerError::new(
        CompilerErrorKind::UnsupportedFeature,
        format!("{label} supports a literal, parameter, or unary negated parameter."),
    ))
}

fn find_expanded_fem_keyword<'a>(
    items: &'a [ExprKind],
    keyword: &str,
    label: &str,
) -> CoreResult<&'a ExprKind> {
    items
        .windows(2)
        .find(|pair| {
            expr_name(&pair[0])
                .ok()
                .is_some_and(|name| normalize_keyword(&name) == keyword)
        })
        .map(|pair| &pair[1])
        .ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Parse,
                format!("Missing required {label}."),
            )
        })
}

fn parse_expanded_fem_scalar_keyword(
    items: &[ExprKind],
    keyword: &str,
    label: &str,
) -> CoreResult<CoreAnalysisScalarExpr> {
    parse_expanded_fem_scalar(find_expanded_fem_keyword(items, keyword, label)?, label)
}

fn parse_expanded_face_tag_keyword(items: &[ExprKind]) -> CoreResult<String> {
    let selector = find_expanded_fem_keyword(items, ":faces", "FEM face selector")?;
    let selector_items = expr_list_items(selector, "FEM face selector")?;
    if selector_items.len() != 2 || expr_name(&selector_items[0]).ok().as_deref() != Some("tag") {
        return Err(CompilerError::new(
            CompilerErrorKind::UnsupportedFeature,
            "FEM face selector must be `(tag name)`.",
        ));
    }
    expr_value_symbol_or_text(&selector_items[1], "FEM face tag")
}

fn parse_expanded_fem_vector_keyword(
    items: &[ExprKind],
    keyword: &str,
    label: &str,
) -> CoreResult<[CoreAnalysisScalarExpr; 3]> {
    let values = expr_list_items(find_expanded_fem_keyword(items, keyword, label)?, label)?;
    if values.len() != 3 {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            format!("{label} must contain exactly three components."),
        ));
    }
    Ok([
        parse_expanded_fem_scalar(&values[0], label)?,
        parse_expanded_fem_scalar(&values[1], label)?,
        parse_expanded_fem_scalar(&values[2], label)?,
    ])
}

fn parse_expanded_optional_fem_vector_keyword(
    items: &[ExprKind],
    keyword: &str,
    label: &str,
) -> CoreResult<[Option<CoreAnalysisScalarExpr>; 3]> {
    let values = expr_list_items(find_expanded_fem_keyword(items, keyword, label)?, label)?;
    if values.len() != 3 {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            format!("{label} must contain exactly three components."),
        ));
    }
    let parse_component = |value: &ExprKind| -> CoreResult<Option<CoreAnalysisScalarExpr>> {
        if expr_name(value)
            .ok()
            .is_some_and(|name| matches!(name.as_str(), "free" | "_"))
        {
            Ok(None)
        } else {
            parse_expanded_fem_scalar(value, label).map(Some)
        }
    };
    Ok([
        parse_component(&values[0])?,
        parse_component(&values[1])?,
        parse_component(&values[2])?,
    ])
}

fn parse_expanded_local_refinement(value: &ExprKind) -> CoreResult<CoreAnalysisLocalRefinement> {
    let items = expr_list_items(value, "local FEM refinement")?;
    Ok(CoreAnalysisLocalRefinement {
        face_tag: parse_expanded_face_tag_keyword(&items)?,
        size: parse_expanded_fem_scalar_keyword(&items, ":size", "local refinement size")?,
    })
}

fn parse_expanded_named_analysis_keyword_value(
    items: &[ExprKind],
    keyword: &str,
    label: &str,
) -> CoreResult<String> {
    let mut index = 2usize;
    while index + 1 < items.len() {
        let name = expr_name(&items[index])
            .ok()
            .map(|name| normalize_keyword(&name))
            .unwrap_or_default();
        if name == keyword {
            let value = expr_value_symbol_or_text(&items[index + 1], label)?;
            if value.trim().is_empty() {
                return Err(CompilerError::new(
                    CompilerErrorKind::Parse,
                    format!("{label} must not be empty."),
                ));
            }
            return Ok(value);
        }
        index += 2;
    }
    Err(CompilerError::new(
        CompilerErrorKind::Parse,
        format!("Missing required {label}."),
    ))
}

fn parse_expanded_named_analysis_keyword_list(
    items: &[ExprKind],
    keyword: &str,
    label: &str,
) -> CoreResult<Vec<String>> {
    let mut index = 2usize;
    while index + 1 < items.len() {
        let name = expr_name(&items[index])
            .ok()
            .map(|name| normalize_keyword(&name))
            .unwrap_or_default();
        if name == keyword {
            let values = expr_list_items(&items[index + 1], label)?
                .iter()
                .map(|value| expr_value_symbol_or_text(value, label))
                .collect::<CoreResult<Vec<_>>>()?;
            if values.is_empty() {
                return Err(CompilerError::new(
                    CompilerErrorKind::Parse,
                    format!("{label} must not be empty."),
                ));
            }
            return Ok(values);
        }
        index += 2;
    }
    Err(CompilerError::new(
        CompilerErrorKind::Parse,
        format!("Missing required {label}."),
    ))
}

fn parse_expanded_analysis_item_id(items: &[ExprKind], label: &str) -> CoreResult<String> {
    expr_value_symbol_or_text(
        items.get(1).ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Parse,
                format!("`{label}` expects an id."),
            )
        })?,
        &format!("{label} id"),
    )
}

fn parse_expanded_named_analysis_keyword_number(
    items: &[ExprKind],
    keyword: &str,
    label: &str,
) -> CoreResult<f64> {
    let value = find_expanded_analysis_keyword(items, keyword, label)?;
    expr_number_value(value, label)
}

fn parse_expanded_named_analysis_keyword_bool(
    items: &[ExprKind],
    keyword: &str,
    label: &str,
) -> CoreResult<bool> {
    let value = find_expanded_analysis_keyword(items, keyword, label)?;
    expr_bool_value(value, label)
}

fn find_expanded_analysis_keyword<'a>(
    items: &'a [ExprKind],
    keyword: &str,
    label: &str,
) -> CoreResult<&'a ExprKind> {
    let mut index = 2usize;
    while index + 1 < items.len() {
        if expr_name(&items[index])
            .ok()
            .is_some_and(|name| normalize_keyword(&name) == keyword)
        {
            return Ok(&items[index + 1]);
        }
        index += 2;
    }
    Err(CompilerError::new(
        CompilerErrorKind::Parse,
        format!("Missing required {label}."),
    ))
}

fn parse_expanded_node(
    value: &ExprKind,
    next_node: &mut u64,
    param_ids: &BTreeMap<String, ParamId>,
    helpers: &ExpandedHelperMap,
    node_refs: &BTreeMap<String, NodeId>,
    local_names: &BTreeSet<String>,
    helper_stack: &BTreeSet<String>,
) -> CoreResult<CoreNode> {
    let id = {
        let current = *next_node;
        *next_node += 1;
        NodeId::new(current)
    };

    let (kind, value_kind) = match value {
        ExprKind::Atom(atom) => match &atom.syn.ty {
            TokenType::BooleanLiteral(flag) => (
                CoreNodeKind::Literal(CoreLiteral::Boolean(*flag)),
                CoreValueKind::Boolean,
            ),
            TokenType::Number(_number) => (
                CoreNodeKind::Literal(CoreLiteral::Number(expr_number_value(
                    value,
                    "number literal",
                )?)),
                CoreValueKind::Number,
            ),
            TokenType::StringLiteral(text) => (
                CoreNodeKind::Literal(CoreLiteral::Text(text.to_string())),
                CoreValueKind::Text,
            ),
            TokenType::Identifier(symbol) | TokenType::Keyword(symbol) => {
                let symbol = symbol.to_string();
                if let Some((number, _)) = parse_numeric_text_with_optional_unit(&symbol) {
                    (
                        CoreNodeKind::Literal(CoreLiteral::Number(number)),
                        CoreValueKind::Number,
                    )
                } else {
                    match symbol.as_str() {
                        "start" => (
                            CoreNodeKind::Literal(CoreLiteral::Symbol(CoreSymbol::Start)),
                            CoreValueKind::Any,
                        ),
                        "end" => (
                            CoreNodeKind::Literal(CoreLiteral::Symbol(CoreSymbol::End)),
                            CoreValueKind::Any,
                        ),
                        "xy" => (
                            CoreNodeKind::Literal(CoreLiteral::Symbol(CoreSymbol::Xy)),
                            CoreValueKind::Any,
                        ),
                        "yz" => (
                            CoreNodeKind::Literal(CoreLiteral::Symbol(CoreSymbol::Yz)),
                            CoreValueKind::Any,
                        ),
                        "xz" => (
                            CoreNodeKind::Literal(CoreLiteral::Symbol(CoreSymbol::Xz)),
                            CoreValueKind::Any,
                        ),
                        "min" => (
                            CoreNodeKind::Literal(CoreLiteral::Symbol(CoreSymbol::Min)),
                            CoreValueKind::Any,
                        ),
                        "center" => (
                            CoreNodeKind::Literal(CoreLiteral::Symbol(CoreSymbol::Center)),
                            CoreValueKind::Any,
                        ),
                        "max" => (
                            CoreNodeKind::Literal(CoreLiteral::Symbol(CoreSymbol::Max)),
                            CoreValueKind::Any,
                        ),
                        "true" => (
                            CoreNodeKind::Literal(CoreLiteral::Boolean(true)),
                            CoreValueKind::Boolean,
                        ),
                        "false" => (
                            CoreNodeKind::Literal(CoreLiteral::Boolean(false)),
                            CoreValueKind::Boolean,
                        ),
                        name if local_names.contains(name) => (
                            CoreNodeKind::Reference(CoreReference::Local(name.to_string())),
                            CoreValueKind::Any,
                        ),
                        name if node_refs.contains_key(name) => (
                            CoreNodeKind::Reference(CoreReference::Node(
                                *node_refs.get(name).unwrap(),
                            )),
                            CoreValueKind::Any,
                        ),
                        name if param_ids.contains_key(name) => (
                            CoreNodeKind::Reference(CoreReference::Parameter(
                                *param_ids.get(name).unwrap(),
                            )),
                            CoreValueKind::Any,
                        ),
                        name => {
                            if let Some(ExpandedHelper::Value(helper_expr)) = helpers.get(name) {
                                if helper_stack.contains(name) {
                                    return Err(CompilerError::new(
                                    CompilerErrorKind::UnsupportedFeature,
                                    format!(
                                        "Recursive helper value `{}` is not supported by expanded AST compile.",
                                        name
                                    ),
                                ));
                                }
                                let mut next_stack = helper_stack.clone();
                                next_stack.insert(name.to_string());
                                return parse_expanded_node(
                                    helper_expr,
                                    next_node,
                                    param_ids,
                                    helpers,
                                    node_refs,
                                    local_names,
                                    &next_stack,
                                );
                            }
                            (
                                CoreNodeKind::Reference(CoreReference::Local(name.to_string())),
                                CoreValueKind::Any,
                            )
                        }
                    }
                }
            }
            other => {
                return Err(CompilerError::new(
                    CompilerErrorKind::UnsupportedFeature,
                    format!("Unsupported Steel value in CAD compiler: {:?}", other),
                ))
            }
        },
        ExprKind::List(_) | ExprKind::Vector(_) => {
            let items = expr_list_items(value, "node expression")?;
            if is_point_literal_expr(&items) {
                match items.len() {
                    2 => (
                        CoreNodeKind::Literal(CoreLiteral::Point2([
                            expr_number_value(&items[0], "point x")?,
                            expr_number_value(&items[1], "point y")?,
                        ])),
                        CoreValueKind::Point2,
                    ),
                    3 => (
                        CoreNodeKind::Literal(CoreLiteral::Point3([
                            expr_number_value(&items[0], "point x")?,
                            expr_number_value(&items[1], "point y")?,
                            expr_number_value(&items[2], "point z")?,
                        ])),
                        CoreValueKind::Point3,
                    ),
                    _ => unreachable!(),
                }
            } else if let Some(head) = items.first() {
                if let Some(op_name) = expr_name(head)
                    .ok()
                    .filter(|_| expr_numeric_literal(head).is_none())
                    .map(|name| normalize_hygienic_op_name(&name))
                {
                    if op_name == "build" {
                        let build = parse_expanded_build_node(
                            &items,
                            next_node,
                            param_ids,
                            helpers,
                            local_names,
                            helper_stack,
                        )?;
                        (build, CoreValueKind::Solid)
                    } else if op_name == "hole" {
                        parse_expanded_typed_hole_call(&items[1..], next_node)?
                    } else if op_name == "analysis" {
                        return Err(CompilerError::new(
                            CompilerErrorKind::TypeMismatch,
                            "analysis declarations are top-level metadata and cannot be used as geometry.",
                        ));
                    } else if matches!(op_name.as_str(), "fem-max" | "fem-min") {
                        return Err(CompilerError::new(
                            CompilerErrorKind::TypeMismatch,
                            "FEM results cannot drive same-version geometry: analysis-to-geometry cycle. Run parameter edit -> geometry preview -> FEM -> metric inspection as an outer sequence.",
                        ));
                    } else if op_name == "verify" {
                        return Err(CompilerError::new(
                            CompilerErrorKind::UnsupportedFeature,
                            "`verify` is top-level only in this slice.",
                        ));
                    } else if op_name == "list" {
                        parse_expanded_list_node(
                            &items[1..],
                            next_node,
                            param_ids,
                            helpers,
                            node_refs,
                            local_names,
                            helper_stack,
                        )?
                    } else if op_name == "append" {
                        parse_expanded_append_node(
                            &items[1..],
                            next_node,
                            param_ids,
                            helpers,
                            node_refs,
                            local_names,
                            helper_stack,
                        )?
                    } else if op_name == "reverse" {
                        parse_expanded_reverse_node(
                            &items[1..],
                            next_node,
                            param_ids,
                            helpers,
                            node_refs,
                            local_names,
                            helper_stack,
                        )?
                    } else if op_name == "range" {
                        parse_expanded_range_node(
                            &items[1..],
                            next_node,
                            param_ids,
                            helpers,
                            node_refs,
                            local_names,
                            helper_stack,
                        )?
                    } else if op_name == "map" {
                        parse_expanded_map_node(
                            &op_name,
                            &items[1..],
                            next_node,
                            param_ids,
                            helpers,
                            node_refs,
                            local_names,
                            helper_stack,
                        )?
                    } else if op_name == "filter" {
                        parse_expanded_filter_node(
                            &items[1..],
                            next_node,
                            param_ids,
                            helpers,
                            node_refs,
                            local_names,
                            helper_stack,
                        )?
                    } else if matches!(op_name.as_str(), "fold" | "reduce" | "foldl") {
                        parse_expanded_fold_node(
                            &op_name,
                            &items[1..],
                            next_node,
                            param_ids,
                            helpers,
                            node_refs,
                            local_names,
                            helper_stack,
                        )?
                    } else if op_name == "zip" {
                        parse_expanded_zip_node(
                            &items[1..],
                            next_node,
                            param_ids,
                            helpers,
                            node_refs,
                            local_names,
                            helper_stack,
                        )?
                    } else if op_name == "enumerate" {
                        parse_expanded_enumerate_node(
                            &items[1..],
                            next_node,
                            param_ids,
                            helpers,
                            node_refs,
                            local_names,
                            helper_stack,
                        )?
                    } else if op_name == "linspace" {
                        parse_expanded_linspace_node(
                            &items[1..],
                            next_node,
                            param_ids,
                            helpers,
                            node_refs,
                            local_names,
                            helper_stack,
                        )?
                    } else if matches!(op_name.as_str(), "jitter2" | "superellipse-point") {
                        parse_expanded_point_helper_node(
                            &op_name,
                            &items[1..],
                            next_node,
                            param_ids,
                            helpers,
                            node_refs,
                            local_names,
                            helper_stack,
                        )?
                    } else if matches!(
                        op_name.as_str(),
                        "jittered-grid"
                            | "polar-points"
                            | "organic-loop"
                            | "wave-loop"
                            | "voronoi-cells"
                            | "lorenz-points"
                            | "rossler-points"
                            | "logistic-bifurcation-points"
                            | "henon-points"
                    ) {
                        parse_expanded_fancy_list_node(
                            &op_name,
                            &items[1..],
                            next_node,
                            param_ids,
                            helpers,
                            node_refs,
                            local_names,
                            helper_stack,
                        )?
                    } else if matches!(
                        op_name.as_str(),
                        "flat-map" | "concat-map" | "flat_map" | "concat_map"
                    ) {
                        parse_expanded_flat_map_node(
                            &op_name,
                            &items[1..],
                            next_node,
                            param_ids,
                            helpers,
                            node_refs,
                            local_names,
                            helper_stack,
                        )?
                    } else if op_name == "apply" {
                        parse_expanded_apply_node(
                            &items[1..],
                            next_node,
                            param_ids,
                            helpers,
                            node_refs,
                            local_names,
                            helper_stack,
                        )?
                    } else if matches!(
                        head,
                        ExprKind::Atom(atom) if matches!(&atom.syn.ty, TokenType::Keyword(_))
                    ) {
                        (
                            CoreNodeKind::List(
                                items
                                    .iter()
                                    .map(|item| {
                                        parse_expanded_node(
                                            item,
                                            next_node,
                                            param_ids,
                                            helpers,
                                            node_refs,
                                            local_names,
                                            helper_stack,
                                        )
                                    })
                                    .collect::<CoreResult<Vec<_>>>()?,
                            ),
                            CoreValueKind::List,
                        )
                    } else if op_name == "if" && items.len() == 4 {
                        (
                            CoreNodeKind::If {
                                condition: Box::new(parse_expanded_node(
                                    &items[1],
                                    next_node,
                                    param_ids,
                                    helpers,
                                    node_refs,
                                    local_names,
                                    helper_stack,
                                )?),
                                then_branch: Box::new(parse_expanded_node(
                                    &items[2],
                                    next_node,
                                    param_ids,
                                    helpers,
                                    node_refs,
                                    local_names,
                                    helper_stack,
                                )?),
                                else_branch: Box::new(parse_expanded_node(
                                    &items[3],
                                    next_node,
                                    param_ids,
                                    helpers,
                                    node_refs,
                                    local_names,
                                    helper_stack,
                                )?),
                            },
                            CoreValueKind::Any,
                        )
                    } else if op_name == "let" && items.len() == 3 {
                        parse_expanded_let_node(
                            &items[1],
                            &items[2],
                            next_node,
                            param_ids,
                            helpers,
                            node_refs,
                            local_names,
                            helper_stack,
                        )?
                    } else if op_name == "let*" && items.len() == 3 {
                        parse_expanded_let_star_node(
                            &items[1],
                            &items[2],
                            next_node,
                            param_ids,
                            helpers,
                            node_refs,
                            local_names,
                            helper_stack,
                        )?
                    } else if local_names.contains(&op_name)
                        || node_refs.contains_key(&op_name)
                        || param_ids.contains_key(&op_name)
                        // `decode_expanded_expr` strips `list` heads, so a
                        // list literal whose first element is a let*-bound
                        // value (a non-callable Value helper) arrives here
                        // shaped like a call. Treat it as a list literal.
                        || matches!(helpers.get(&op_name), Some(ExpandedHelper::Value(_)))
                    {
                        (
                            CoreNodeKind::List(
                                items
                                    .iter()
                                    .map(|item| {
                                        parse_expanded_node(
                                            item,
                                            next_node,
                                            param_ids,
                                            helpers,
                                            node_refs,
                                            local_names,
                                            helper_stack,
                                        )
                                    })
                                    .collect::<CoreResult<Vec<_>>>()?,
                            ),
                            CoreValueKind::List,
                        )
                    } else if !local_names.contains(&op_name)
                        && !node_refs.contains_key(&op_name)
                        && !param_ids.contains_key(&op_name)
                        && matches!(helpers.get(&op_name), Some(ExpandedHelper::Function { .. }))
                    {
                        let Some(ExpandedHelper::Function { params, body }) = helpers.get(&op_name)
                        else {
                            unreachable!();
                        };
                        if helper_stack.contains(&op_name) {
                            return Err(CompilerError::new(
                                CompilerErrorKind::UnsupportedFeature,
                                format!(
                                    "Recursive helper function `{}` is not supported by expanded AST compile.",
                                    op_name
                                ),
                            ));
                        }
                        if params.len() != items.len().saturating_sub(1) {
                            return Err(CompilerError::new(
                                CompilerErrorKind::UnsupportedFeature,
                                format!(
                                    "Helper `{}` expected {} arguments, received {}.",
                                    op_name,
                                    params.len(),
                                    items.len().saturating_sub(1)
                                ),
                            ));
                        }
                        let mut next_stack = helper_stack.clone();
                        next_stack.insert(op_name.clone());
                        let mut bindings = Vec::new();
                        let mut nested_locals = local_names.clone();
                        for (param, arg_expr) in params.iter().zip(items.iter().skip(1)) {
                            let value = parse_expanded_node(
                                arg_expr,
                                next_node,
                                param_ids,
                                helpers,
                                node_refs,
                                local_names,
                                helper_stack,
                            )?;
                            bindings.push(CoreBinding {
                                name: param.clone(),
                                value,
                            });
                            nested_locals.insert(param.clone());
                        }
                        let body = parse_expanded_node(
                            body,
                            next_node,
                            param_ids,
                            helpers,
                            node_refs,
                            &nested_locals,
                            &next_stack,
                        )?;
                        let value_kind = body.value_kind;
                        (
                            CoreNodeKind::Let {
                                bindings,
                                body: Box::new(body),
                            },
                            value_kind,
                        )
                    } else {
                        let mut args = Vec::new();
                        let mut keywords = Vec::new();
                        let mut index = 1usize;
                        let mut body_locals = local_names.clone();
                        if matches!(
                            op_name.as_str(),
                            "repeat" | "repeat-union" | "repeat-compound" | "repeat-pick"
                        ) {
                            if let Some(index_symbol) = items.get(1).and_then(expr_identifier) {
                                body_locals.insert(index_symbol);
                            }
                        }
                        while index < items.len() {
                            if let ExprKind::Atom(atom) = &items[index] {
                                if let TokenType::Keyword(name) = &atom.syn.ty {
                                    let normalized = normalize_keyword(&name.to_string());
                                    if normalized.starts_with(':') && index + 1 < items.len() {
                                        let value = parse_expanded_node(
                                            &items[index + 1],
                                            next_node,
                                            param_ids,
                                            helpers,
                                            node_refs,
                                            &body_locals,
                                            helper_stack,
                                        )?;
                                        let keyword_name =
                                            normalized.trim_start_matches(':').to_string();
                                        keywords.push(
                                            match selector_payload_for_keyword(
                                                &keyword_name,
                                                &value,
                                            )? {
                                                Some(selector) => CoreKeywordArg::selector(
                                                    keyword_name.clone(),
                                                    value.clone(),
                                                    selector,
                                                ),
                                                None => CoreKeywordArg::expr(
                                                    keyword_name.clone(),
                                                    value,
                                                ),
                                            },
                                        );
                                        index += 2;
                                        continue;
                                    }
                                }
                            }
                            args.push(parse_expanded_node(
                                &items[index],
                                next_node,
                                param_ids,
                                helpers,
                                node_refs,
                                &body_locals,
                                helper_stack,
                            )?);
                            index += 1;
                        }
                        if op_name == "ring" {
                            parse_ring_alias_call(args, keywords, next_node)?
                        } else {
                            let value_kind = infer_call_value_kind(&op_name, &args);
                            (
                                CoreNodeKind::Call {
                                    op: map_operation(&op_name),
                                    args,
                                    keywords,
                                },
                                value_kind,
                            )
                        }
                    }
                } else {
                    (
                        CoreNodeKind::List(
                            items
                                .iter()
                                .map(|item| {
                                    parse_expanded_node(
                                        item,
                                        next_node,
                                        param_ids,
                                        helpers,
                                        node_refs,
                                        local_names,
                                        helper_stack,
                                    )
                                })
                                .collect::<CoreResult<Vec<_>>>()?,
                        ),
                        CoreValueKind::List,
                    )
                }
            } else {
                (CoreNodeKind::List(Vec::new()), CoreValueKind::List)
            }
        }
        ExprKind::If(if_expr) => (
            CoreNodeKind::If {
                condition: Box::new(parse_expanded_node(
                    &if_expr.test_expr,
                    next_node,
                    param_ids,
                    helpers,
                    node_refs,
                    local_names,
                    helper_stack,
                )?),
                then_branch: Box::new(parse_expanded_node(
                    &if_expr.then_expr,
                    next_node,
                    param_ids,
                    helpers,
                    node_refs,
                    local_names,
                    helper_stack,
                )?),
                else_branch: Box::new(parse_expanded_node(
                    &if_expr.else_expr,
                    next_node,
                    param_ids,
                    helpers,
                    node_refs,
                    local_names,
                    helper_stack,
                )?),
            },
            CoreValueKind::Any,
        ),
        ExprKind::Let(let_expr) => parse_expanded_let_struct(
            let_expr,
            next_node,
            param_ids,
            helpers,
            node_refs,
            local_names,
            helper_stack,
        )?,
        ExprKind::Begin(begin) => {
            let mut items = Vec::new();
            for item in &begin.exprs {
                items.push(parse_expanded_node(
                    item,
                    next_node,
                    param_ids,
                    helpers,
                    node_refs,
                    local_names,
                    helper_stack,
                )?);
            }
            let value_kind = items
                .last()
                .map(|node| node.value_kind)
                .unwrap_or(CoreValueKind::List);
            (CoreNodeKind::Group(items), value_kind)
        }
        other => {
            return Err(CompilerError::new(
                CompilerErrorKind::UnsupportedFeature,
                format!("Unsupported Steel value in CAD compiler: {:?}", other),
            ))
        }
    };

    Ok(core_node_with_span(
        id,
        kind,
        value_kind,
        expr_source_span(value),
    ))
}

fn core_node_with_span(
    id: NodeId,
    kind: CoreNodeKind,
    value_kind: CoreValueKind,
    span: Option<SourceSpan>,
) -> CoreNode {
    let mut node = CoreNode::new(id, kind, value_kind);
    if let Some(span) = span {
        node = node.with_span(span);
    }
    node
}

fn alloc_node_id(next_node: &mut u64) -> NodeId {
    let current = *next_node;
    *next_node += 1;
    NodeId::new(current)
}

fn expr_source_span(value: &ExprKind) -> Option<SourceSpan> {
    let span = value.span();
    if span.start == 0 && span.end == 0 && span.source_id.is_none() {
        return None;
    }
    Some(SourceSpan::new(
        span.source_id().map(|id| SourceFileId::new(id.0 as u64)),
        span.start(),
        span.end(),
    ))
}

fn parse_expanded_let_struct(
    let_expr: &Let,
    next_node: &mut u64,
    param_ids: &BTreeMap<String, ParamId>,
    helpers: &ExpandedHelperMap,
    node_refs: &BTreeMap<String, NodeId>,
    local_names: &BTreeSet<String>,
    helper_stack: &BTreeSet<String>,
) -> CoreResult<(CoreNodeKind, CoreValueKind)> {
    let mut bindings = Vec::new();
    let mut nested_locals = local_names.clone();
    for (name_expr, value_expr) in &let_expr.bindings {
        let name = expr_value_symbol_or_text(name_expr, "let binding name")?;
        let value = parse_expanded_node(
            value_expr,
            next_node,
            param_ids,
            helpers,
            node_refs,
            local_names,
            helper_stack,
        )?;
        bindings.push(CoreBinding {
            name: name.clone(),
            value,
        });
        nested_locals.insert(name);
    }
    let body = parse_expanded_node(
        &let_expr.body_expr,
        next_node,
        param_ids,
        helpers,
        node_refs,
        &nested_locals,
        helper_stack,
    )?;
    let value_kind = body.value_kind;
    Ok((
        CoreNodeKind::Let {
            bindings,
            body: Box::new(body),
        },
        value_kind,
    ))
}

fn parse_expanded_list_node(
    args: &[ExprKind],
    next_node: &mut u64,
    param_ids: &BTreeMap<String, ParamId>,
    helpers: &ExpandedHelperMap,
    node_refs: &BTreeMap<String, NodeId>,
    local_names: &BTreeSet<String>,
    helper_stack: &BTreeSet<String>,
) -> CoreResult<(CoreNodeKind, CoreValueKind)> {
    let items = args
        .iter()
        .map(|arg| {
            parse_expanded_node(
                arg,
                next_node,
                param_ids,
                helpers,
                node_refs,
                local_names,
                helper_stack,
            )
        })
        .collect::<CoreResult<Vec<_>>>()?;
    let value_kind = infer_list_value_kind(&items);
    Ok((CoreNodeKind::List(items), value_kind))
}

fn parse_expanded_append_node(
    args: &[ExprKind],
    next_node: &mut u64,
    param_ids: &BTreeMap<String, ParamId>,
    helpers: &ExpandedHelperMap,
    node_refs: &BTreeMap<String, NodeId>,
    local_names: &BTreeSet<String>,
    helper_stack: &BTreeSet<String>,
) -> CoreResult<(CoreNodeKind, CoreValueKind)> {
    let nodes = args
        .iter()
        .map(|arg| {
            parse_expanded_sequence_source(
                arg,
                next_node,
                param_ids,
                helpers,
                node_refs,
                local_names,
                helper_stack,
            )
        })
        .collect::<CoreResult<Vec<_>>>()?;
    // Arguments that aren't literal lists (deferred `map`, references) can't
    // be flattened at compile time; lower to a deferred `append` call for the
    // backends to evaluate.
    if !nodes.iter().all(node_is_static_list) {
        return Ok((
            CoreNodeKind::Call {
                op: CoreOperation::Custom("append".to_string()),
                args: nodes,
                keywords: Vec::new(),
            },
            CoreValueKind::List,
        ));
    }
    let mut combined = Vec::new();
    for node in nodes {
        combined.extend(extract_list_items(node, "`append`", next_node)?);
    }
    let value_kind = infer_list_value_kind(&combined);
    Ok((CoreNodeKind::List(combined), value_kind))
}

/// True when the node is a literal list whose items are known at compile
/// time (mirrors the shapes `extract_list_items` can flatten).
fn node_is_static_list(node: &CoreNode) -> bool {
    match &node.kind {
        CoreNodeKind::List(_) => true,
        CoreNodeKind::Let { body, .. } => node_is_static_list(body),
        _ => false,
    }
}

fn parse_expanded_reverse_node(
    args: &[ExprKind],
    next_node: &mut u64,
    param_ids: &BTreeMap<String, ParamId>,
    helpers: &ExpandedHelperMap,
    node_refs: &BTreeMap<String, NodeId>,
    local_names: &BTreeSet<String>,
    helper_stack: &BTreeSet<String>,
) -> CoreResult<(CoreNodeKind, CoreValueKind)> {
    if args.len() != 1 {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            "`reverse` expects exactly one list.",
        ));
    }
    let node = parse_expanded_node(
        &args[0],
        next_node,
        param_ids,
        helpers,
        node_refs,
        local_names,
        helper_stack,
    )?;
    if !node_is_static_list(&node) {
        // Reversal of a deferred list (e.g. a param-dependent `map`) must
        // happen at evaluation time; dropping it silently would flip the
        // point order of authored paths.
        return Ok((
            CoreNodeKind::Call {
                op: CoreOperation::Custom("reverse".to_string()),
                args: vec![node],
                keywords: Vec::new(),
            },
            CoreValueKind::List,
        ));
    }
    let mut items = extract_list_items(node, "`reverse`", next_node)?;
    items.reverse();
    let value_kind = infer_list_value_kind(&items);
    Ok((CoreNodeKind::List(items), value_kind))
}

fn parse_expanded_range_node(
    args: &[ExprKind],
    next_node: &mut u64,
    param_ids: &BTreeMap<String, ParamId>,
    helpers: &ExpandedHelperMap,
    node_refs: &BTreeMap<String, NodeId>,
    local_names: &BTreeSet<String>,
    helper_stack: &BTreeSet<String>,
) -> CoreResult<(CoreNodeKind, CoreValueKind)> {
    let (start_expr, end_expr) = match args {
        [end] => (None, end),
        [start, end] => (Some(start), end),
        _ => {
            return Err(CompilerError::new(
                CompilerErrorKind::Parse,
                "`range` expects one or two integer bounds.",
            ))
        }
    };

    let literal_start = match start_expr {
        Some(start) => parse_optional_integer_literal(start, "`range` start")?,
        None => Some(0),
    };
    let literal_end = parse_optional_integer_literal(end_expr, "`range` end")?;
    if let (Some(start), Some(end)) = (literal_start, literal_end) {
        if end < start {
            return Err(CompilerError::new(
                CompilerErrorKind::TypeMismatch,
                "`range` end must be greater than or equal to start.",
            ));
        }
        let items = (start..end)
            .map(|value| {
                core_node_with_span(
                    alloc_node_id(next_node),
                    CoreNodeKind::Literal(CoreLiteral::Number(value as f64)),
                    CoreValueKind::Number,
                    None,
                )
            })
            .collect::<Vec<_>>();
        return Ok((CoreNodeKind::List(items), CoreValueKind::List));
    }

    let start = match start_expr {
        Some(start) => parse_expanded_node(
            start,
            next_node,
            param_ids,
            helpers,
            node_refs,
            local_names,
            helper_stack,
        )?,
        None => number_literal_node(0.0, next_node, expr_source_span(end_expr)),
    };
    let end = parse_expanded_node(
        end_expr,
        next_node,
        param_ids,
        helpers,
        node_refs,
        local_names,
        helper_stack,
    )?;
    Ok((
        CoreNodeKind::Range {
            start: Box::new(start),
            end: Box::new(end),
        },
        CoreValueKind::List,
    ))
}

fn parse_expanded_map_node(
    op_name: &str,
    args: &[ExprKind],
    next_node: &mut u64,
    param_ids: &BTreeMap<String, ParamId>,
    helpers: &ExpandedHelperMap,
    node_refs: &BTreeMap<String, NodeId>,
    local_names: &BTreeSet<String>,
    helper_stack: &BTreeSet<String>,
) -> CoreResult<(CoreNodeKind, CoreValueKind)> {
    if args.len() < 2 {
        return Err(sequence_arity_error(
            &format!("`{}`", op_name),
            "function and at least one list",
            args.len(),
            args.first().and_then(expr_source_span),
        ));
    }
    let parsed_sources = args[1..]
        .iter()
        .map(|arg| {
            parse_expanded_sequence_source(
                arg,
                next_node,
                param_ids,
                helpers,
                node_refs,
                local_names,
                helper_stack,
            )
        })
        .collect::<CoreResult<Vec<_>>>()?;
    let mut static_sources = Vec::new();
    let mut all_static = true;
    for source in &parsed_sources {
        match extract_list_items(
            clone_node_with_fresh_ids(source, next_node),
            &format!("`{}` source", op_name),
            next_node,
        ) {
            Ok(items) => static_sources.push(items),
            Err(_err) if source.value_kind == CoreValueKind::List => {
                all_static = false;
                break;
            }
            Err(err) => return Err(err),
        }
    }
    if !all_static {
        return parse_expanded_dynamic_map_node(
            op_name,
            &args[0],
            parsed_sources,
            next_node,
            param_ids,
            helpers,
            node_refs,
            local_names,
            helper_stack,
        );
    }

    let mapped = zip_sequence_sources(static_sources)
        .into_iter()
        .map(|items| {
            compile_sequence_callable_application(
                op_name,
                &args[0],
                items,
                next_node,
                param_ids,
                helpers,
                node_refs,
                local_names,
                helper_stack,
            )
        })
        .collect::<CoreResult<Vec<_>>>()?;
    let value_kind = infer_list_value_kind(&mapped);
    Ok((CoreNodeKind::List(mapped), value_kind))
}

fn parse_expanded_sequence_source(
    value: &ExprKind,
    next_node: &mut u64,
    param_ids: &BTreeMap<String, ParamId>,
    helpers: &ExpandedHelperMap,
    node_refs: &BTreeMap<String, NodeId>,
    local_names: &BTreeSet<String>,
    helper_stack: &BTreeSet<String>,
) -> CoreResult<CoreNode> {
    if let ExprKind::List(list) = value {
        if is_point_literal_expr(&list.args) {
            let (kind, _) = parse_expanded_list_node(
                &list.args,
                next_node,
                param_ids,
                helpers,
                node_refs,
                local_names,
                helper_stack,
            )?;
            return Ok(core_node_with_span(
                alloc_node_id(next_node),
                kind,
                CoreValueKind::List,
                expr_source_span(value),
            ));
        }
    }
    parse_expanded_node(
        value,
        next_node,
        param_ids,
        helpers,
        node_refs,
        local_names,
        helper_stack,
    )
}

fn parse_expanded_dynamic_map_node(
    op_name: &str,
    callable: &ExprKind,
    sources: Vec<CoreNode>,
    next_node: &mut u64,
    param_ids: &BTreeMap<String, ParamId>,
    helpers: &ExpandedHelperMap,
    node_refs: &BTreeMap<String, NodeId>,
    local_names: &BTreeSet<String>,
    helper_stack: &BTreeSet<String>,
) -> CoreResult<(CoreNodeKind, CoreValueKind)> {
    let (params, body_expr, nested_stack) = match callable {
        ExprKind::LambdaFunction(lambda) => {
            if lambda.rest || lambda.kwargs {
                return Err(sequence_callable_kind_error(
                    &format!("`{}`", op_name),
                    "fixed-arity function",
                    "variadic function",
                    expr_source_span(callable),
                ));
            }
            let params = lambda
                .args
                .iter()
                .map(|arg| {
                    expr_identifier(arg).ok_or_else(|| {
                        sequence_callable_kind_error(
                            &format!("`{}` lambda parameter", op_name),
                            "symbol",
                            &expr_actual_kind_label(arg),
                            expr_source_span(arg),
                        )
                    })
                })
                .collect::<CoreResult<Vec<_>>>()?;
            (params, lambda.body.clone(), helper_stack.clone())
        }
        func if expr_identifier(func)
            .and_then(|name| helpers.get(&name).map(|helper| (name, helper)))
            .is_some() =>
        {
            let (name, helper) = expr_identifier(func)
                .and_then(|helper_name| {
                    helpers
                        .get(&helper_name)
                        .map(|helper| (helper_name, helper))
                })
                .unwrap();
            let ExpandedHelper::Function { params, body } = helper else {
                return Err(sequence_callable_kind_error(
                    &format!("`{}`", op_name),
                    "function",
                    "value",
                    expr_source_span(callable),
                ));
            };
            if helper_stack.contains(&name) {
                return Err(CompilerError::new(
                    CompilerErrorKind::UnsupportedFeature,
                    format!("Recursive helper function `{}` is not supported.", name),
                )
                .with_span(expr_source_span(callable).unwrap_or(SourceSpan::new(None, 0, 0))));
            }
            let mut nested_stack = helper_stack.clone();
            nested_stack.insert(name);
            (params.clone(), body.clone(), nested_stack)
        }
        _ => {
            return Err(sequence_callable_kind_error(
                &format!("`{}`", op_name),
                "lambda or helper function for dynamic list source",
                &expr_actual_kind_label(callable),
                expr_source_span(callable),
            ))
        }
    };
    if params.len() != sources.len() {
        return Err(sequence_callable_arity_error(
            &format!("`{}`", op_name),
            sources.len(),
            params.len(),
            expr_source_span(callable),
        ));
    }

    let mut nested_locals = local_names.clone();
    for param in &params {
        nested_locals.insert(param.clone());
    }
    let body = parse_expanded_node(
        &body_expr,
        next_node,
        param_ids,
        helpers,
        node_refs,
        &nested_locals,
        &nested_stack,
    )?;
    Ok((
        CoreNodeKind::Map {
            params,
            sources,
            body: Box::new(body),
        },
        CoreValueKind::List,
    ))
}

fn parse_expanded_apply_node(
    args: &[ExprKind],
    next_node: &mut u64,
    param_ids: &BTreeMap<String, ParamId>,
    helpers: &ExpandedHelperMap,
    node_refs: &BTreeMap<String, NodeId>,
    local_names: &BTreeSet<String>,
    helper_stack: &BTreeSet<String>,
) -> CoreResult<(CoreNodeKind, CoreValueKind)> {
    if args.len() < 2 {
        return Err(sequence_arity_error(
            "`apply`",
            "function and list argument",
            args.len(),
            args.first().and_then(expr_source_span),
        ));
    }
    let target_name = expr_identifier(&args[0])
        .map(|name| normalize_hygienic_op_name(&name))
        .ok_or_else(|| {
            sequence_callable_kind_error(
                "`apply`",
                "global CAD operation",
                &expr_actual_kind_label(&args[0]),
                expr_source_span(&args[0]),
            )
        })?;
    if local_names.contains(&target_name)
        || node_refs.contains_key(&target_name)
        || param_ids.contains_key(&target_name)
    {
        return Err(sequence_callable_kind_error(
            "`apply`",
            "global CAD operation",
            "reference",
            expr_source_span(&args[0]),
        ));
    }
    if !is_apply_splice_operation(&target_name) {
        return Err(CompilerError::new(
            CompilerErrorKind::UnsupportedFeature,
            if target_name == "loft" {
                "`apply` does not support `loft`; use `(loft distance profile1 profile2 ...)` with explicit profiles.".to_string()
            } else {
                format!("`apply` currently supports CAD variadic operations, got `{target_name}`.")
            },
        )
        .with_span(expr_source_span(&args[0]).unwrap_or(SourceSpan::new(None, 0, 0))));
    }

    let fixed_args = args[1..args.len() - 1]
        .iter()
        .map(|arg| {
            parse_expanded_node(
                arg,
                next_node,
                param_ids,
                helpers,
                node_refs,
                local_names,
                helper_stack,
            )
        })
        .collect::<CoreResult<Vec<_>>>()?;
    let list = parse_expanded_node(
        args.last().expect("apply list arg"),
        next_node,
        param_ids,
        helpers,
        node_refs,
        local_names,
        helper_stack,
    )?;
    if list.value_kind != CoreValueKind::List {
        return Err(sequence_type_mismatch_error(
            "`apply` final argument",
            "list",
            core_value_kind_label(list.value_kind),
            list.span,
        ));
    }
    Ok((
        CoreNodeKind::Apply {
            op: map_operation(&target_name),
            args: fixed_args,
            list: Box::new(list),
        },
        infer_value_kind(&target_name),
    ))
}

fn parse_expanded_filter_node(
    args: &[ExprKind],
    next_node: &mut u64,
    param_ids: &BTreeMap<String, ParamId>,
    helpers: &ExpandedHelperMap,
    node_refs: &BTreeMap<String, NodeId>,
    local_names: &BTreeSet<String>,
    helper_stack: &BTreeSet<String>,
) -> CoreResult<(CoreNodeKind, CoreValueKind)> {
    if args.len() != 2 {
        return Err(sequence_arity_error(
            "`filter`",
            "predicate and one list",
            args.len(),
            args.first().and_then(expr_source_span),
        ));
    }
    let mut sources = collect_sequence_sources(
        "filter",
        &args[1..],
        next_node,
        param_ids,
        helpers,
        node_refs,
        local_names,
        helper_stack,
    )?;
    let items = sources.pop().expect("filter source list");
    let filtered = items
        .into_iter()
        .map(|item| {
            let keep = compile_sequence_callable_application(
                "filter",
                &args[0],
                vec![clone_node_with_fresh_ids(&item, next_node)],
                next_node,
                param_ids,
                helpers,
                node_refs,
                local_names,
                helper_stack,
            )?;
            Ok((item, evaluate_sequence_boolean("filter", &keep)?))
        })
        .collect::<CoreResult<Vec<_>>>()?
        .into_iter()
        .filter_map(|(item, keep)| keep.then_some(item))
        .collect::<Vec<_>>();
    let value_kind = infer_list_value_kind(&filtered);
    Ok((CoreNodeKind::List(filtered), value_kind))
}

fn parse_expanded_fold_node(
    op_name: &str,
    args: &[ExprKind],
    next_node: &mut u64,
    param_ids: &BTreeMap<String, ParamId>,
    helpers: &ExpandedHelperMap,
    node_refs: &BTreeMap<String, NodeId>,
    local_names: &BTreeSet<String>,
    helper_stack: &BTreeSet<String>,
) -> CoreResult<(CoreNodeKind, CoreValueKind)> {
    if args.len() != 3 {
        return Err(sequence_arity_error(
            &format!("`{}`", op_name),
            "function, initial value, and one list",
            args.len(),
            args.first().and_then(expr_source_span),
        ));
    }
    let mut sources = collect_sequence_sources(
        op_name,
        &args[2..],
        next_node,
        param_ids,
        helpers,
        node_refs,
        local_names,
        helper_stack,
    )?;
    let items = sources.pop().expect("fold source list");
    let mut accum = parse_expanded_node(
        &args[1],
        next_node,
        param_ids,
        helpers,
        node_refs,
        local_names,
        helper_stack,
    )?;
    for item in items {
        accum = compile_sequence_callable_application(
            op_name,
            &args[0],
            vec![item, accum],
            next_node,
            param_ids,
            helpers,
            node_refs,
            local_names,
            helper_stack,
        )?;
    }
    let value_kind = accum.value_kind;
    Ok((accum.kind, value_kind))
}

fn parse_expanded_zip_node(
    args: &[ExprKind],
    next_node: &mut u64,
    param_ids: &BTreeMap<String, ParamId>,
    helpers: &ExpandedHelperMap,
    node_refs: &BTreeMap<String, NodeId>,
    local_names: &BTreeSet<String>,
    helper_stack: &BTreeSet<String>,
) -> CoreResult<(CoreNodeKind, CoreValueKind)> {
    if args.is_empty() {
        return Err(sequence_arity_error("`zip`", "at least one list", 0, None));
    }
    let zipped = zip_sequence_sources(collect_sequence_sources(
        "zip",
        args,
        next_node,
        param_ids,
        helpers,
        node_refs,
        local_names,
        helper_stack,
    )?)
    .into_iter()
    .map(|items| {
        let value_kind = infer_list_value_kind(&items);
        core_node_with_span(
            alloc_node_id(next_node),
            CoreNodeKind::List(items),
            value_kind,
            None,
        )
    })
    .collect::<Vec<_>>();
    Ok((CoreNodeKind::List(zipped), CoreValueKind::List))
}

fn parse_expanded_enumerate_node(
    args: &[ExprKind],
    next_node: &mut u64,
    param_ids: &BTreeMap<String, ParamId>,
    helpers: &ExpandedHelperMap,
    node_refs: &BTreeMap<String, NodeId>,
    local_names: &BTreeSet<String>,
    helper_stack: &BTreeSet<String>,
) -> CoreResult<(CoreNodeKind, CoreValueKind)> {
    if args.len() != 1 {
        return Err(sequence_arity_error(
            "`enumerate`",
            "one list",
            args.len(),
            args.first().and_then(expr_source_span),
        ));
    }
    let mut sources = collect_sequence_sources(
        "enumerate",
        args,
        next_node,
        param_ids,
        helpers,
        node_refs,
        local_names,
        helper_stack,
    )?;
    let items = sources.pop().expect("enumerate source list");
    let enumerated = items
        .into_iter()
        .enumerate()
        .map(|(index, item)| {
            let pair = vec![
                number_literal_node(index as f64, next_node, expr_source_span(&args[0])),
                item,
            ];
            core_node_with_span(
                alloc_node_id(next_node),
                CoreNodeKind::List(pair),
                CoreValueKind::List,
                expr_source_span(&args[0]),
            )
        })
        .collect::<Vec<_>>();
    Ok((CoreNodeKind::List(enumerated), CoreValueKind::List))
}

fn parse_expanded_linspace_node(
    args: &[ExprKind],
    next_node: &mut u64,
    param_ids: &BTreeMap<String, ParamId>,
    helpers: &ExpandedHelperMap,
    node_refs: &BTreeMap<String, NodeId>,
    local_names: &BTreeSet<String>,
    helper_stack: &BTreeSet<String>,
) -> CoreResult<(CoreNodeKind, CoreValueKind)> {
    if args.len() != 3 {
        return Err(sequence_arity_error(
            "`linspace`",
            "start, end, and count",
            args.len(),
            args.first().and_then(expr_source_span),
        ));
    }
    let count = parse_integer_literal(&args[2], "`linspace` count")?;
    if count < 1 {
        return Err(sequence_type_mismatch_error(
            "`linspace` count",
            "positive integer",
            &count.to_string(),
            expr_source_span(&args[2]),
        ));
    }

    let start_literal = expr_number_value(&args[0], "`linspace` start").ok();
    let end_literal = expr_number_value(&args[1], "`linspace` end").ok();
    let items = if count == 1 {
        if let Some(start) = start_literal {
            vec![number_literal_node(
                start,
                next_node,
                expr_source_span(&args[0]),
            )]
        } else {
            vec![parse_expanded_node(
                &args[0],
                next_node,
                param_ids,
                helpers,
                node_refs,
                local_names,
                helper_stack,
            )?]
        }
    } else if let (Some(start), Some(end)) = (start_literal, end_literal) {
        (0..count)
            .map(|index| {
                let t = index as f64 / (count - 1) as f64;
                let value = start + (end - start) * t;
                number_literal_node(value, next_node, expr_source_span(&args[0]))
            })
            .collect::<Vec<_>>()
    } else {
        (0..count)
            .map(|index| {
                let start = parse_expanded_node(
                    &args[0],
                    next_node,
                    param_ids,
                    helpers,
                    node_refs,
                    local_names,
                    helper_stack,
                )?;
                let end = parse_expanded_node(
                    &args[1],
                    next_node,
                    param_ids,
                    helpers,
                    node_refs,
                    local_names,
                    helper_stack,
                )?;
                let t = number_literal_node(
                    index as f64 / (count - 1) as f64,
                    next_node,
                    expr_source_span(&args[2]),
                );
                Ok(core_node_with_span(
                    alloc_node_id(next_node),
                    CoreNodeKind::Call {
                        op: CoreOperation::Custom("lerp".to_string()),
                        args: vec![start, end, t],
                        keywords: Vec::new(),
                    },
                    CoreValueKind::Number,
                    expr_source_span(&args[0]).or(expr_source_span(&args[1])),
                ))
            })
            .collect::<CoreResult<Vec<_>>>()?
    };
    Ok((CoreNodeKind::List(items), CoreValueKind::List))
}

fn parse_expanded_point_helper_node(
    op_name: &str,
    args: &[ExprKind],
    next_node: &mut u64,
    param_ids: &BTreeMap<String, ParamId>,
    helpers: &ExpandedHelperMap,
    node_refs: &BTreeMap<String, NodeId>,
    local_names: &BTreeSet<String>,
    helper_stack: &BTreeSet<String>,
) -> CoreResult<(CoreNodeKind, CoreValueKind)> {
    let parse = |expr: &ExprKind, next_node: &mut u64| {
        parse_expanded_node(
            expr,
            next_node,
            param_ids,
            helpers,
            node_refs,
            local_names,
            helper_stack,
        )
    };
    let point = match op_name {
        "jitter2" => {
            if args.len() != 4 {
                return Err(sequence_arity_error(
                    "`jitter2`",
                    "x, y, amount, and seed",
                    args.len(),
                    args.first().and_then(expr_source_span),
                ));
            }
            jitter_point_nodes(
                parse(&args[0], next_node)?,
                parse(&args[1], next_node)?,
                parse(&args[2], next_node)?,
                parse(&args[3], next_node)?,
                next_node,
                args.first().and_then(expr_source_span),
            )
        }
        "superellipse-point" => {
            if args.len() != 4 {
                return Err(sequence_arity_error(
                    "`superellipse-point`",
                    "rx, ry, n, and t",
                    args.len(),
                    args.first().and_then(expr_source_span),
                ));
            }
            let span = args.first().and_then(expr_source_span);
            let angle = mul_number_node(
                number_literal_node(std::f64::consts::TAU, next_node, span),
                parse(&args[3], next_node)?,
                next_node,
                span,
            );
            let exponent = div_number_node(
                number_literal_node(2.0, next_node, span),
                parse(&args[2], next_node)?,
                next_node,
                span,
            );
            vec![
                mul_number_node(
                    parse(&args[0], next_node)?,
                    call_number_node(
                        "signed-pow",
                        vec![
                            call_number_node("cos", vec![angle.clone()], next_node, span),
                            exponent.clone(),
                        ],
                        next_node,
                        span,
                    ),
                    next_node,
                    span,
                ),
                mul_number_node(
                    parse(&args[1], next_node)?,
                    call_number_node(
                        "signed-pow",
                        vec![
                            call_number_node("sin", vec![angle], next_node, span),
                            exponent,
                        ],
                        next_node,
                        span,
                    ),
                    next_node,
                    span,
                ),
            ]
        }
        _ => unreachable!(),
    };
    Ok((CoreNodeKind::List(point), CoreValueKind::Point2))
}

fn parse_expanded_fancy_list_node(
    op_name: &str,
    args: &[ExprKind],
    next_node: &mut u64,
    param_ids: &BTreeMap<String, ParamId>,
    helpers: &ExpandedHelperMap,
    node_refs: &BTreeMap<String, NodeId>,
    local_names: &BTreeSet<String>,
    helper_stack: &BTreeSet<String>,
) -> CoreResult<(CoreNodeKind, CoreValueKind)> {
    let span = args.first().and_then(expr_source_span);
    let parse = |expr: &ExprKind, next_node: &mut u64| {
        parse_expanded_node(
            expr,
            next_node,
            param_ids,
            helpers,
            node_refs,
            local_names,
            helper_stack,
        )
    };
    let mut points = Vec::new();
    match op_name {
        "polar-points" => {
            if args.len() != 2 {
                return Err(sequence_arity_error(
                    "`polar-points`",
                    "count and radius",
                    args.len(),
                    span,
                ));
            }
            let count = parse_positive_count(&args[0], "`polar-points` count")?;
            for index in 0..count {
                let angle = number_literal_node(
                    std::f64::consts::TAU * index as f64 / count as f64,
                    next_node,
                    span,
                );
                points.push(point2_node(
                    mul_number_node(
                        parse(&args[1], next_node)?,
                        call_number_node("cos", vec![angle.clone()], next_node, span),
                        next_node,
                        span,
                    ),
                    mul_number_node(
                        parse(&args[1], next_node)?,
                        call_number_node("sin", vec![angle], next_node, span),
                        next_node,
                        span,
                    ),
                    next_node,
                    span,
                ));
            }
        }
        "organic-loop" => {
            if args.len() != 4 {
                return Err(sequence_arity_error(
                    "`organic-loop`",
                    "count, radius, amount, and seed",
                    args.len(),
                    span,
                ));
            }
            let count = parse_positive_count(&args[0], "`organic-loop` count")?;
            for index in 0..count {
                let angle = number_literal_node(
                    std::f64::consts::TAU * index as f64 / count as f64,
                    next_node,
                    span,
                );
                let radius = add_number_node(
                    parse(&args[1], next_node)?,
                    mul_number_node(
                        parse(&args[2], next_node)?,
                        call_number_node(
                            "hash-signed",
                            vec![
                                number_literal_node(index as f64, next_node, span),
                                number_literal_node(count as f64, next_node, span),
                                parse(&args[3], next_node)?,
                            ],
                            next_node,
                            span,
                        ),
                        next_node,
                        span,
                    ),
                    next_node,
                    span,
                );
                points.push(point2_node(
                    mul_number_node(
                        radius.clone(),
                        call_number_node("cos", vec![angle.clone()], next_node, span),
                        next_node,
                        span,
                    ),
                    mul_number_node(
                        radius,
                        call_number_node("sin", vec![angle], next_node, span),
                        next_node,
                        span,
                    ),
                    next_node,
                    span,
                ));
            }
        }
        "wave-loop" => {
            if args.len() != 6 {
                return Err(sequence_arity_error(
                    "`wave-loop`",
                    "count, rx, ry, amp, waves, and seed",
                    args.len(),
                    span,
                ));
            }
            let count = parse_positive_count(&args[0], "`wave-loop` count")?;
            for index in 0..count {
                let angle = number_literal_node(
                    std::f64::consts::TAU * index as f64 / count as f64,
                    next_node,
                    span,
                );
                let wave_phase = add_number_node(
                    mul_number_node(parse(&args[4], next_node)?, angle.clone(), next_node, span),
                    mul_number_node(
                        number_literal_node(std::f64::consts::TAU, next_node, span),
                        call_number_node(
                            "hash01",
                            vec![
                                number_literal_node(index as f64, next_node, span),
                                parse(&args[4], next_node)?,
                                parse(&args[5], next_node)?,
                            ],
                            next_node,
                            span,
                        ),
                        next_node,
                        span,
                    ),
                    next_node,
                    span,
                );
                let wave = mul_number_node(
                    parse(&args[3], next_node)?,
                    call_number_node("sin", vec![wave_phase], next_node, span),
                    next_node,
                    span,
                );
                points.push(point2_node(
                    mul_number_node(
                        add_number_node(parse(&args[1], next_node)?, wave.clone(), next_node, span),
                        call_number_node("cos", vec![angle.clone()], next_node, span),
                        next_node,
                        span,
                    ),
                    mul_number_node(
                        add_number_node(parse(&args[2], next_node)?, wave, next_node, span),
                        call_number_node("sin", vec![angle], next_node, span),
                        next_node,
                        span,
                    ),
                    next_node,
                    span,
                ));
            }
        }
        "jittered-grid" | "voronoi-cells" => {
            if args.len() != 6 {
                return Err(sequence_arity_error(
                    &format!("`{}`", op_name),
                    "rows, cols, dx, dy, amount, and seed",
                    args.len(),
                    span,
                ));
            }
            let rows = parse_positive_count(&args[0], &format!("`{}` rows", op_name))?;
            let cols = parse_positive_count(&args[1], &format!("`{}` cols", op_name))?;
            for row in 0..rows {
                for col in 0..cols {
                    let x = mul_number_node(
                        number_literal_node(col as f64 - (cols - 1) as f64 / 2.0, next_node, span),
                        parse(&args[2], next_node)?,
                        next_node,
                        span,
                    );
                    let y = mul_number_node(
                        number_literal_node(row as f64 - (rows - 1) as f64 / 2.0, next_node, span),
                        parse(&args[3], next_node)?,
                        next_node,
                        span,
                    );
                    let seed = add_number_node(
                        parse(&args[5], next_node)?,
                        number_literal_node((row * 1009 + col) as f64, next_node, span),
                        next_node,
                        span,
                    );
                    let mut jittered = jitter_point_nodes(
                        x,
                        y,
                        parse(&args[4], next_node)?,
                        seed,
                        next_node,
                        span,
                    );
                    let jy = jittered.pop().expect("jitter2 y");
                    let jx = jittered.pop().expect("jitter2 x");
                    points.push(point2_node(jx, jy, next_node, span));
                }
            }
        }
        "lorenz-points" => {
            if args.len() != 3 {
                return Err(sequence_arity_error(
                    "`lorenz-points`",
                    "count, dt, and scale",
                    args.len(),
                    span,
                ));
            }
            let count = parse_positive_count(&args[0], "`lorenz-points` count")?;
            if let Ok(dt) = expr_number_value(&args[1], "`lorenz-points` dt") {
                let scale = parse(&args[2], next_node)?;
                let mut x = 0.1_f64;
                let mut y = 0.0_f64;
                let mut z = 0.0_f64;
                let sigma = 10.0_f64;
                let rho = 28.0_f64;
                let beta = 8.0_f64 / 3.0_f64;
                for _ in 0..count {
                    let dx = sigma * (y - x);
                    let dy = x * (rho - z) - y;
                    let dz = x * y - beta * z;
                    x += dt * dx;
                    y += dt * dy;
                    z += dt * dz;
                    points.push(bounded_point3_node(
                        mul_number_node(
                            scale.clone(),
                            number_literal_node(x / 30.0, next_node, span),
                            next_node,
                            span,
                        ),
                        mul_number_node(
                            scale.clone(),
                            number_literal_node(y / 30.0, next_node, span),
                            next_node,
                            span,
                        ),
                        mul_number_node(
                            scale.clone(),
                            number_literal_node(z / 50.0, next_node, span),
                            next_node,
                            span,
                        ),
                        scale.clone(),
                        next_node,
                        span,
                    ));
                }
            } else {
                let mut x = number_literal_node(0.1, next_node, span);
                let mut y = number_literal_node(0.0, next_node, span);
                let mut z = number_literal_node(0.0, next_node, span);
                for _ in 0..count {
                    let sigma = number_literal_node(10.0, next_node, span);
                    let rho = number_literal_node(28.0, next_node, span);
                    let beta = div_number_node(
                        number_literal_node(8.0, next_node, span),
                        number_literal_node(3.0, next_node, span),
                        next_node,
                        span,
                    );
                    let dx = mul_number_node(
                        sigma,
                        sub_number_node(y.clone(), x.clone(), next_node, span),
                        next_node,
                        span,
                    );
                    let dy = sub_number_node(
                        mul_number_node(
                            x.clone(),
                            sub_number_node(rho, z.clone(), next_node, span),
                            next_node,
                            span,
                        ),
                        y.clone(),
                        next_node,
                        span,
                    );
                    let dz = sub_number_node(
                        mul_number_node(x.clone(), y.clone(), next_node, span),
                        mul_number_node(beta, z.clone(), next_node, span),
                        next_node,
                        span,
                    );
                    x = add_number_node(
                        x,
                        mul_number_node(parse(&args[1], next_node)?, dx, next_node, span),
                        next_node,
                        span,
                    );
                    y = add_number_node(
                        y,
                        mul_number_node(parse(&args[1], next_node)?, dy, next_node, span),
                        next_node,
                        span,
                    );
                    z = add_number_node(
                        z,
                        mul_number_node(parse(&args[1], next_node)?, dz, next_node, span),
                        next_node,
                        span,
                    );
                    let scale = parse(&args[2], next_node)?;
                    points.push(bounded_point3_node(
                        mul_number_node(
                            scale.clone(),
                            div_number_node(
                                x.clone(),
                                number_literal_node(30.0, next_node, span),
                                next_node,
                                span,
                            ),
                            next_node,
                            span,
                        ),
                        mul_number_node(
                            scale.clone(),
                            div_number_node(
                                y.clone(),
                                number_literal_node(30.0, next_node, span),
                                next_node,
                                span,
                            ),
                            next_node,
                            span,
                        ),
                        mul_number_node(
                            scale.clone(),
                            div_number_node(
                                z.clone(),
                                number_literal_node(50.0, next_node, span),
                                next_node,
                                span,
                            ),
                            next_node,
                            span,
                        ),
                        scale,
                        next_node,
                        span,
                    ));
                }
            }
        }
        "rossler-points" => {
            if args.len() != 3 {
                return Err(sequence_arity_error(
                    "`rossler-points`",
                    "count, dt, and scale",
                    args.len(),
                    span,
                ));
            }
            let count = parse_positive_count(&args[0], "`rossler-points` count")?;
            let dt = expr_number_value(&args[1], "`rossler-points` dt")?;
            let scale = parse(&args[2], next_node)?;
            let mut x = 0.1;
            let mut y = 0.0;
            let mut z = 0.0;
            for _ in 0..count {
                let dx = -(y + z);
                let dy = x + 0.2 * y;
                let dz = 0.2 + z * (x - 5.7);
                x += dt * dx;
                y += dt * dy;
                z += dt * dz;
                points.push(bounded_point3_node(
                    mul_number_node(
                        scale.clone(),
                        number_literal_node(x / 15.0, next_node, span),
                        next_node,
                        span,
                    ),
                    mul_number_node(
                        scale.clone(),
                        number_literal_node(y / 15.0, next_node, span),
                        next_node,
                        span,
                    ),
                    mul_number_node(
                        scale.clone(),
                        number_literal_node(z / 30.0, next_node, span),
                        next_node,
                        span,
                    ),
                    scale.clone(),
                    next_node,
                    span,
                ));
            }
        }
        "logistic-bifurcation-points" => {
            if args.len() != 4 {
                return Err(sequence_arity_error(
                    "`logistic-bifurcation-points`",
                    "r-count, samples, transient, and scale",
                    args.len(),
                    span,
                ));
            }
            let r_count = parse_positive_count(&args[0], "`logistic-bifurcation-points` r-count")?;
            let samples = parse_positive_count(&args[1], "`logistic-bifurcation-points` samples")?;
            let transient =
                parse_nonnegative_count(&args[2], "`logistic-bifurcation-points` transient")?;
            let scale = parse(&args[3], next_node)?;
            for ri in 0..r_count {
                let r = if r_count == 1 {
                    2.5
                } else {
                    2.5 + 1.5 * (ri as f64 / (r_count - 1) as f64)
                };
                let mut x = 0.2
                    + 0.6 * ecky_deterministic::hash01(ri as f64, samples as f64, transient as f64);
                for _ in 0..transient {
                    x = r * x * (1.0 - x);
                }
                for _ in 0..samples {
                    x = r * x * (1.0 - x);
                    let y_pos = mul_number_node(
                        scale.clone(),
                        number_literal_node(2.0 * x - 1.0, next_node, span),
                        next_node,
                        span,
                    );
                    points.push(bounded_point2_node(
                        mul_number_node(
                            scale.clone(),
                            number_literal_node(2.0 * ((r - 2.5) / 1.5) - 1.0, next_node, span),
                            next_node,
                            span,
                        ),
                        y_pos,
                        scale.clone(),
                        next_node,
                        span,
                    ));
                }
            }
        }
        "henon-points" => {
            if args.len() != 2 {
                return Err(sequence_arity_error(
                    "`henon-points`",
                    "count and scale",
                    args.len(),
                    span,
                ));
            }
            let count = parse_positive_count(&args[0], "`henon-points` count")?;
            let scale = parse(&args[1], next_node)?;
            let mut x = 0.1;
            let mut y = 0.0;
            for _ in 0..count {
                let nx = 1.0 - 1.4 * x * x + y;
                let ny = 0.3 * x;
                x = nx;
                y = ny;
                points.push(bounded_point2_node(
                    mul_number_node(
                        scale.clone(),
                        number_literal_node(x / 2.0, next_node, span),
                        next_node,
                        span,
                    ),
                    mul_number_node(
                        scale.clone(),
                        number_literal_node(y / 2.0, next_node, span),
                        next_node,
                        span,
                    ),
                    scale.clone(),
                    next_node,
                    span,
                ));
            }
        }
        _ => unreachable!(),
    }
    Ok((CoreNodeKind::List(points), CoreValueKind::List))
}

fn parse_positive_count(value: &ExprKind, context: &str) -> CoreResult<usize> {
    let count = parse_integer_literal(value, context)?;
    if count < 1 {
        return Err(sequence_type_mismatch_error(
            context,
            "positive integer",
            &count.to_string(),
            expr_source_span(value),
        ));
    }
    Ok(count as usize)
}

fn parse_nonnegative_count(value: &ExprKind, context: &str) -> CoreResult<usize> {
    let count = parse_integer_literal(value, context)?;
    if count < 0 {
        return Err(sequence_type_mismatch_error(
            context,
            "nonnegative integer",
            &count.to_string(),
            expr_source_span(value),
        ));
    }
    Ok(count as usize)
}

fn jitter_point_nodes(
    x: CoreNode,
    y: CoreNode,
    amount: CoreNode,
    seed: CoreNode,
    next_node: &mut u64,
    span: Option<SourceSpan>,
) -> Vec<CoreNode> {
    let x_hash = call_number_node(
        "hash-signed",
        vec![x.clone(), y.clone(), seed.clone()],
        next_node,
        span,
    );
    let y_hash = call_number_node(
        "hash-signed",
        vec![
            add_number_node(
                x.clone(),
                number_literal_node(19.19, next_node, span),
                next_node,
                span,
            ),
            add_number_node(
                y.clone(),
                number_literal_node(7.73, next_node, span),
                next_node,
                span,
            ),
            add_number_node(
                seed,
                number_literal_node(31.0, next_node, span),
                next_node,
                span,
            ),
        ],
        next_node,
        span,
    );
    vec![
        add_number_node(
            x,
            mul_number_node(amount.clone(), x_hash, next_node, span),
            next_node,
            span,
        ),
        add_number_node(
            y,
            mul_number_node(amount, y_hash, next_node, span),
            next_node,
            span,
        ),
    ]
}

fn point2_node(
    x: CoreNode,
    y: CoreNode,
    next_node: &mut u64,
    span: Option<SourceSpan>,
) -> CoreNode {
    core_node_with_span(
        alloc_node_id(next_node),
        CoreNodeKind::List(vec![x, y]),
        CoreValueKind::Point2,
        span,
    )
}

fn bounded_point2_node(
    x: CoreNode,
    y: CoreNode,
    scale: CoreNode,
    next_node: &mut u64,
    span: Option<SourceSpan>,
) -> CoreNode {
    point2_node(
        clamp_to_scale_node(x, scale.clone(), next_node, span),
        clamp_to_scale_node(y, scale, next_node, span),
        next_node,
        span,
    )
}

fn point3_node(
    x: CoreNode,
    y: CoreNode,
    z: CoreNode,
    next_node: &mut u64,
    span: Option<SourceSpan>,
) -> CoreNode {
    core_node_with_span(
        alloc_node_id(next_node),
        CoreNodeKind::List(vec![x, y, z]),
        CoreValueKind::Point3,
        span,
    )
}

fn bounded_point3_node(
    x: CoreNode,
    y: CoreNode,
    z: CoreNode,
    scale: CoreNode,
    next_node: &mut u64,
    span: Option<SourceSpan>,
) -> CoreNode {
    point3_node(
        clamp_to_scale_node(x, scale.clone(), next_node, span),
        clamp_to_scale_node(y, scale.clone(), next_node, span),
        clamp_to_scale_node(z, scale, next_node, span),
        next_node,
        span,
    )
}

fn clamp_to_scale_node(
    value: CoreNode,
    scale: CoreNode,
    next_node: &mut u64,
    span: Option<SourceSpan>,
) -> CoreNode {
    call_number_node(
        "clamp",
        vec![
            value,
            neg_number_node(scale.clone(), next_node, span),
            scale,
        ],
        next_node,
        span,
    )
}

fn call_number_node(
    name: &str,
    args: Vec<CoreNode>,
    next_node: &mut u64,
    span: Option<SourceSpan>,
) -> CoreNode {
    core_node_with_span(
        alloc_node_id(next_node),
        CoreNodeKind::Call {
            op: CoreOperation::Custom(name.to_string()),
            args,
            keywords: Vec::new(),
        },
        CoreValueKind::Number,
        span,
    )
}

fn add_number_node(
    left: CoreNode,
    right: CoreNode,
    next_node: &mut u64,
    span: Option<SourceSpan>,
) -> CoreNode {
    call_number_node("+", vec![left, right], next_node, span)
}

fn sub_number_node(
    left: CoreNode,
    right: CoreNode,
    next_node: &mut u64,
    span: Option<SourceSpan>,
) -> CoreNode {
    call_number_node("-", vec![left, right], next_node, span)
}

fn neg_number_node(value: CoreNode, next_node: &mut u64, span: Option<SourceSpan>) -> CoreNode {
    call_number_node("-", vec![value], next_node, span)
}

fn mul_number_node(
    left: CoreNode,
    right: CoreNode,
    next_node: &mut u64,
    span: Option<SourceSpan>,
) -> CoreNode {
    call_number_node("*", vec![left, right], next_node, span)
}

fn div_number_node(
    left: CoreNode,
    right: CoreNode,
    next_node: &mut u64,
    span: Option<SourceSpan>,
) -> CoreNode {
    call_number_node("/", vec![left, right], next_node, span)
}

fn parse_expanded_flat_map_node(
    op_name: &str,
    args: &[ExprKind],
    next_node: &mut u64,
    param_ids: &BTreeMap<String, ParamId>,
    helpers: &ExpandedHelperMap,
    node_refs: &BTreeMap<String, NodeId>,
    local_names: &BTreeSet<String>,
    helper_stack: &BTreeSet<String>,
) -> CoreResult<(CoreNodeKind, CoreValueKind)> {
    let (mapped_kind, mapped_value_kind) = parse_expanded_map_node(
        op_name,
        args,
        next_node,
        param_ids,
        helpers,
        node_refs,
        local_names,
        helper_stack,
    )?;
    let mapped = core_node_with_span(
        alloc_node_id(next_node),
        mapped_kind,
        mapped_value_kind,
        args.first().and_then(expr_source_span),
    );
    if let CoreNodeKind::List(items) = &mapped.kind {
        if items.iter().all(node_is_static_list) {
            let mut flattened = Vec::new();
            for item in items {
                flattened.extend(extract_list_items(
                    clone_node_with_fresh_ids(item, next_node),
                    &format!("`{}` result", op_name),
                    next_node,
                )?);
            }
            let kind = infer_list_value_kind(&flattened);
            return Ok((CoreNodeKind::List(flattened), kind));
        }
    }
    // Keep symbolic counts and callback results until parameter evaluation.
    // Core already represents map and variadic apply, so concatenation needs
    // neither eager default substitution nor a second sequence representation.
    Ok((
        CoreNodeKind::Apply {
            op: CoreOperation::Custom("append".to_string()),
            args: Vec::new(),
            list: Box::new(mapped),
        },
        CoreValueKind::List,
    ))
}

fn collect_sequence_sources(
    op_name: &str,
    args: &[ExprKind],
    next_node: &mut u64,
    param_ids: &BTreeMap<String, ParamId>,
    helpers: &ExpandedHelperMap,
    node_refs: &BTreeMap<String, NodeId>,
    local_names: &BTreeSet<String>,
    helper_stack: &BTreeSet<String>,
) -> CoreResult<Vec<Vec<CoreNode>>> {
    args.iter()
        .map(|arg| {
            let node = parse_expanded_sequence_source(
                arg,
                next_node,
                param_ids,
                helpers,
                node_refs,
                local_names,
                helper_stack,
            )?;
            extract_list_items(node, &format!("`{}` source", op_name), next_node)
        })
        .collect::<CoreResult<Vec<_>>>()
}

fn zip_sequence_sources(sources: Vec<Vec<CoreNode>>) -> Vec<Vec<CoreNode>> {
    let shortest = sources.iter().map(Vec::len).min().unwrap_or(0);
    let mut iterators = sources.into_iter().map(Vec::into_iter).collect::<Vec<_>>();
    let mut zipped = Vec::with_capacity(shortest);
    for _ in 0..shortest {
        zipped.push(
            iterators
                .iter_mut()
                .map(|items| items.next().expect("zip rows stay in bounds"))
                .collect::<Vec<_>>(),
        );
    }
    zipped
}

fn compile_sequence_callable_application(
    op_name: &str,
    callable: &ExprKind,
    args: Vec<CoreNode>,
    next_node: &mut u64,
    param_ids: &BTreeMap<String, ParamId>,
    helpers: &ExpandedHelperMap,
    node_refs: &BTreeMap<String, NodeId>,
    local_names: &BTreeSet<String>,
    helper_stack: &BTreeSet<String>,
) -> CoreResult<CoreNode> {
    match callable {
        ExprKind::LambdaFunction(lambda) => {
            if lambda.rest || lambda.kwargs {
                return Err(sequence_callable_kind_error(
                    &format!("`{}`", op_name),
                    "fixed-arity function",
                    "variadic function",
                    expr_source_span(callable),
                ));
            }
            let params = lambda
                .args
                .iter()
                .map(|arg| {
                    expr_identifier(arg).ok_or_else(|| {
                        sequence_callable_kind_error(
                            &format!("`{}` lambda parameter", op_name),
                            "symbol",
                            &expr_actual_kind_label(arg),
                            expr_source_span(arg),
                        )
                    })
                })
                .collect::<CoreResult<Vec<_>>>()?;
            if params.len() != args.len() {
                return Err(sequence_callable_arity_error(
                    &format!("`{}`", op_name),
                    args.len(),
                    params.len(),
                    expr_source_span(callable),
                ));
            }
            compile_sequence_function_body(
                callable,
                params,
                &lambda.body,
                args,
                next_node,
                param_ids,
                helpers,
                node_refs,
                local_names,
                helper_stack,
            )
        }
        func if expr_identifier(func)
            .and_then(|name| helpers.get(&name).map(|helper| (name, helper)))
            .is_some() =>
        {
            let (name, helper) = expr_identifier(func)
                .and_then(|helper_name| {
                    helpers
                        .get(&helper_name)
                        .map(|helper| (helper_name, helper))
                })
                .unwrap();
            let ExpandedHelper::Function { params, body } = helper else {
                return Err(sequence_callable_kind_error(
                    &format!("`{}`", op_name),
                    "function",
                    "value",
                    expr_source_span(callable),
                ));
            };
            if helper_stack.contains(&name) {
                return Err(CompilerError::new(
                    CompilerErrorKind::UnsupportedFeature,
                    format!("Recursive helper function `{}` is not supported.", name),
                )
                .with_span(expr_source_span(callable).unwrap_or(SourceSpan::new(None, 0, 0))));
            }
            if params.len() != args.len() {
                return Err(sequence_callable_arity_error(
                    &format!("`{}`", op_name),
                    args.len(),
                    params.len(),
                    expr_source_span(callable),
                ));
            }
            let mut nested_stack = helper_stack.clone();
            nested_stack.insert(name);
            compile_sequence_function_body(
                callable,
                params.clone(),
                body,
                args,
                next_node,
                param_ids,
                helpers,
                node_refs,
                local_names,
                &nested_stack,
            )
        }
        ExprKind::Atom(_) => {
            let Some(name) = expr_identifier(callable) else {
                return Err(sequence_callable_kind_error(
                    &format!("`{}`", op_name),
                    "function",
                    &expr_actual_kind_label(callable),
                    expr_source_span(callable),
                ));
            };
            if matches!(helpers.get(&name), Some(ExpandedHelper::Value(_))) {
                return Err(sequence_callable_kind_error(
                    &format!("`{}`", op_name),
                    "function",
                    "helper value",
                    expr_source_span(callable),
                ));
            }
            if local_names.contains(&name)
                || node_refs.contains_key(&name)
                || param_ids.contains_key(&name)
            {
                return Err(sequence_callable_kind_error(
                    &format!("`{}`", op_name),
                    "global function",
                    "reference",
                    expr_source_span(callable),
                ));
            }
            compile_named_sequence_application(&name, callable, args, next_node)
        }
        _ => Err(sequence_callable_kind_error(
            &format!("`{}`", op_name),
            "function",
            &expr_actual_kind_label(callable),
            expr_source_span(callable),
        )),
    }
}

fn compile_sequence_function_body(
    callable: &ExprKind,
    params: Vec<String>,
    body_expr: &ExprKind,
    args: Vec<CoreNode>,
    next_node: &mut u64,
    param_ids: &BTreeMap<String, ParamId>,
    helpers: &ExpandedHelperMap,
    node_refs: &BTreeMap<String, NodeId>,
    local_names: &BTreeSet<String>,
    helper_stack: &BTreeSet<String>,
) -> CoreResult<CoreNode> {
    let mut nested_locals = local_names.clone();
    for param in &params {
        nested_locals.insert(param.clone());
    }
    let body = parse_expanded_node(
        body_expr,
        next_node,
        param_ids,
        helpers,
        node_refs,
        &nested_locals,
        helper_stack,
    )?;
    let value_kind = body.value_kind;
    let bindings = params
        .into_iter()
        .zip(args)
        .map(|(name, value)| CoreBinding { name, value })
        .collect::<Vec<_>>();
    Ok(core_node_with_span(
        alloc_node_id(next_node),
        CoreNodeKind::Let {
            bindings,
            body: Box::new(body),
        },
        value_kind,
        expr_source_span(callable).or(expr_source_span(body_expr)),
    ))
}

fn compile_named_sequence_application(
    name: &str,
    callable: &ExprKind,
    args: Vec<CoreNode>,
    next_node: &mut u64,
) -> CoreResult<CoreNode> {
    let span = expr_source_span(callable);
    if name == "list" {
        let value_kind = infer_list_value_kind(&args);
        return Ok(core_node_with_span(
            alloc_node_id(next_node),
            CoreNodeKind::List(args),
            value_kind,
            span,
        ));
    }
    let value_kind = infer_call_value_kind(name, &args);
    Ok(core_node_with_span(
        alloc_node_id(next_node),
        CoreNodeKind::Call {
            op: map_operation(name),
            args,
            keywords: Vec::new(),
        },
        value_kind,
        span,
    ))
}

fn extract_list_items(
    node: CoreNode,
    context: &str,
    next_node: &mut u64,
) -> CoreResult<Vec<CoreNode>> {
    let span = node.span;
    match node.kind {
        CoreNodeKind::List(items) => Ok(items),
        CoreNodeKind::Let { bindings, body } => {
            extract_list_items(*body, context, next_node).map(|items| {
                items
                    .into_iter()
                    .map(|item| wrap_bindings_around_item(&bindings, item, next_node, span))
                    .collect()
            })
        }
        _ => Err(sequence_type_mismatch_error(
            context,
            "list",
            core_value_kind_label(node.value_kind),
            span,
        )),
    }
}

fn wrap_bindings_around_item(
    bindings: &[CoreBinding],
    item: CoreNode,
    next_node: &mut u64,
    span: Option<SourceSpan>,
) -> CoreNode {
    let value_kind = item.value_kind;
    let cloned_bindings = bindings
        .iter()
        .map(|binding| CoreBinding {
            name: binding.name.clone(),
            value: clone_node_with_fresh_ids(&binding.value, next_node),
        })
        .collect::<Vec<_>>();
    core_node_with_span(
        alloc_node_id(next_node),
        CoreNodeKind::Let {
            bindings: cloned_bindings,
            body: Box::new(item),
        },
        value_kind,
        span,
    )
}

fn clone_node_with_fresh_ids(node: &CoreNode, next_node: &mut u64) -> CoreNode {
    let kind = match &node.kind {
        CoreNodeKind::Literal(literal) => CoreNodeKind::Literal(literal.clone()),
        CoreNodeKind::Reference(reference) => CoreNodeKind::Reference(reference.clone()),
        CoreNodeKind::Build { bindings, result } => CoreNodeKind::Build {
            bindings: bindings
                .iter()
                .map(|binding| CoreShapeBinding {
                    name: binding.name.clone(),
                    value: clone_node_with_fresh_ids(&binding.value, next_node),
                })
                .collect(),
            result: Box::new(clone_node_with_fresh_ids(result, next_node)),
        },
        CoreNodeKind::Let { bindings, body } => CoreNodeKind::Let {
            bindings: bindings
                .iter()
                .map(|binding| CoreBinding {
                    name: binding.name.clone(),
                    value: clone_node_with_fresh_ids(&binding.value, next_node),
                })
                .collect(),
            body: Box::new(clone_node_with_fresh_ids(body, next_node)),
        },
        CoreNodeKind::If {
            condition,
            then_branch,
            else_branch,
        } => CoreNodeKind::If {
            condition: Box::new(clone_node_with_fresh_ids(condition, next_node)),
            then_branch: Box::new(clone_node_with_fresh_ids(then_branch, next_node)),
            else_branch: Box::new(clone_node_with_fresh_ids(else_branch, next_node)),
        },
        CoreNodeKind::Call { op, args, keywords } => CoreNodeKind::Call {
            op: op.clone(),
            args: args
                .iter()
                .map(|arg| clone_node_with_fresh_ids(arg, next_node))
                .collect(),
            keywords: keywords
                .iter()
                .map(|keyword| match keyword.selector_payload() {
                    Some(selector) => CoreKeywordArg::selector(
                        keyword.name.clone(),
                        clone_node_with_fresh_ids(keyword.source_node(), next_node),
                        selector.clone(),
                    ),
                    None => CoreKeywordArg::expr(
                        keyword.name.clone(),
                        clone_node_with_fresh_ids(keyword.source_node(), next_node),
                    ),
                })
                .collect(),
        },
        CoreNodeKind::Range { start, end } => CoreNodeKind::Range {
            start: Box::new(clone_node_with_fresh_ids(start, next_node)),
            end: Box::new(clone_node_with_fresh_ids(end, next_node)),
        },
        CoreNodeKind::Map {
            params,
            sources,
            body,
        } => CoreNodeKind::Map {
            params: params.clone(),
            sources: sources
                .iter()
                .map(|source| clone_node_with_fresh_ids(source, next_node))
                .collect(),
            body: Box::new(clone_node_with_fresh_ids(body, next_node)),
        },
        CoreNodeKind::Apply { op, args, list } => CoreNodeKind::Apply {
            op: op.clone(),
            args: args
                .iter()
                .map(|arg| clone_node_with_fresh_ids(arg, next_node))
                .collect(),
            list: Box::new(clone_node_with_fresh_ids(list, next_node)),
        },
        CoreNodeKind::List(items) => CoreNodeKind::List(
            items
                .iter()
                .map(|item| clone_node_with_fresh_ids(item, next_node))
                .collect(),
        ),
        CoreNodeKind::Group(items) => CoreNodeKind::Group(
            items
                .iter()
                .map(|item| clone_node_with_fresh_ids(item, next_node))
                .collect(),
        ),
    };
    core_node_with_span(alloc_node_id(next_node), kind, node.value_kind, node.span)
}

fn evaluate_sequence_boolean(op_name: &str, node: &CoreNode) -> CoreResult<bool> {
    evaluate_core_boolean(op_name, node, &BTreeMap::new())
}

fn evaluate_core_boolean(
    op_name: &str,
    node: &CoreNode,
    env: &BTreeMap<String, CoreNode>,
) -> CoreResult<bool> {
    match &node.kind {
        CoreNodeKind::Literal(CoreLiteral::Boolean(flag)) => Ok(*flag),
        CoreNodeKind::Reference(CoreReference::Local(name)) => evaluate_core_boolean(
            op_name,
            env.get(name).ok_or_else(|| {
                sequence_callable_kind_error(
                    &format!("`{}`", op_name),
                    "bound local reference",
                    "unbound local",
                    node.span,
                )
            })?,
            env,
        ),
        CoreNodeKind::Let { bindings, body } => {
            let mut nested = env.clone();
            for binding in bindings {
                nested.insert(binding.name.clone(), binding.value.clone());
            }
            evaluate_core_boolean(op_name, body, &nested)
        }
        CoreNodeKind::If {
            condition,
            then_branch,
            else_branch,
        } => {
            if evaluate_core_boolean(op_name, condition, env)? {
                evaluate_core_boolean(op_name, then_branch, env)
            } else {
                evaluate_core_boolean(op_name, else_branch, env)
            }
        }
        CoreNodeKind::Call { op, args, .. } => {
            let Some(name) = core_custom_operation_name(op) else {
                return Err(sequence_type_mismatch_error(
                    &format!("`{}`", op_name),
                    "boolean",
                    &node_actual_kind_label(node),
                    node.span,
                ));
            };
            match name {
                "not" => {
                    if args.len() != 1 {
                        return Err(sequence_arity_error(
                            "`not`",
                            "one boolean",
                            args.len(),
                            node.span,
                        ));
                    }
                    Ok(!evaluate_core_boolean(op_name, &args[0], env)?)
                }
                "and" => args.iter().try_fold(true, |acc, arg| {
                    Ok(acc && evaluate_core_boolean(op_name, arg, env)?)
                }),
                "or" => args.iter().try_fold(false, |acc, arg| {
                    Ok(acc || evaluate_core_boolean(op_name, arg, env)?)
                }),
                "=" => {
                    if args.len() != 2 {
                        return Err(sequence_arity_error(
                            "`=`",
                            "two values",
                            args.len(),
                            node.span,
                        ));
                    }
                    if let (Ok(left), Ok(right)) = (
                        evaluate_core_number(op_name, &args[0], env),
                        evaluate_core_number(op_name, &args[1], env),
                    ) {
                        return Ok((left - right).abs() <= f64::EPSILON);
                    }
                    Ok(evaluate_core_stringish(op_name, &args[0], env)?
                        == evaluate_core_stringish(op_name, &args[1], env)?)
                }
                ">" => {
                    compare_core_numbers(op_name, args, env, node.span, |left, right| left > right)
                }
                ">=" => {
                    compare_core_numbers(op_name, args, env, node.span, |left, right| left >= right)
                }
                "<" => {
                    compare_core_numbers(op_name, args, env, node.span, |left, right| left < right)
                }
                "<=" => {
                    compare_core_numbers(op_name, args, env, node.span, |left, right| left <= right)
                }
                "even?" => unary_core_number_predicate(op_name, args, env, node.span, |value| {
                    value.fract().abs() <= f64::EPSILON && (value as i64) % 2 == 0
                }),
                "odd?" => unary_core_number_predicate(op_name, args, env, node.span, |value| {
                    value.fract().abs() <= f64::EPSILON && (value as i64) % 2 != 0
                }),
                "zero?" => unary_core_number_predicate(op_name, args, env, node.span, |value| {
                    value.abs() <= f64::EPSILON
                }),
                "null?" | "empty?" => {
                    if args.len() != 1 {
                        return Err(sequence_arity_error(
                            &format!("`{}`", name),
                            "one list",
                            args.len(),
                            node.span,
                        ));
                    }
                    Ok(matches!(args[0].kind, CoreNodeKind::List(ref items) if items.is_empty()))
                }
                "list?" => {
                    if args.len() != 1 {
                        return Err(sequence_arity_error(
                            "`list?`",
                            "one value",
                            args.len(),
                            node.span,
                        ));
                    }
                    Ok(matches!(args[0].kind, CoreNodeKind::List(_)))
                }
                _ => Err(sequence_type_mismatch_error(
                    &format!("`{}`", op_name),
                    "boolean",
                    &node_actual_kind_label(node),
                    node.span,
                )),
            }
        }
        _ => Err(sequence_type_mismatch_error(
            &format!("`{}`", op_name),
            "boolean",
            &node_actual_kind_label(node),
            node.span,
        )),
    }
}

fn evaluate_core_number(
    op_name: &str,
    node: &CoreNode,
    env: &BTreeMap<String, CoreNode>,
) -> CoreResult<f64> {
    match &node.kind {
        CoreNodeKind::Literal(CoreLiteral::Number(number)) => Ok(*number),
        CoreNodeKind::Reference(CoreReference::Local(name)) => evaluate_core_number(
            op_name,
            env.get(name).ok_or_else(|| {
                sequence_callable_kind_error(
                    &format!("`{}`", op_name),
                    "bound local reference",
                    "unbound local",
                    node.span,
                )
            })?,
            env,
        ),
        CoreNodeKind::Let { bindings, body } => {
            let mut nested = env.clone();
            for binding in bindings {
                nested.insert(binding.name.clone(), binding.value.clone());
            }
            evaluate_core_number(op_name, body, &nested)
        }
        CoreNodeKind::If {
            condition,
            then_branch,
            else_branch,
        } => {
            if evaluate_core_boolean(op_name, condition, env)? {
                evaluate_core_number(op_name, then_branch, env)
            } else {
                evaluate_core_number(op_name, else_branch, env)
            }
        }
        CoreNodeKind::Call { op, args, .. } => {
            let Some(name) = core_custom_operation_name(op) else {
                return Err(sequence_type_mismatch_error(
                    &format!("`{}`", op_name),
                    "number",
                    &node_actual_kind_label(node),
                    node.span,
                ));
            };
            match name {
                "+" => args.iter().try_fold(0.0, |acc, arg| {
                    Ok(acc + evaluate_core_number(op_name, arg, env)?)
                }),
                "-" => {
                    if args.is_empty() {
                        return Err(sequence_arity_error(
                            "`-`",
                            "at least one number",
                            0,
                            node.span,
                        ));
                    }
                    if args.len() == 1 {
                        Ok(-evaluate_core_number(op_name, &args[0], env)?)
                    } else {
                        let first = evaluate_core_number(op_name, &args[0], env)?;
                        args[1..].iter().try_fold(first, |acc, arg| {
                            Ok(acc - evaluate_core_number(op_name, arg, env)?)
                        })
                    }
                }
                "*" => args.iter().try_fold(1.0, |acc, arg| {
                    Ok(acc * evaluate_core_number(op_name, arg, env)?)
                }),
                "/" => {
                    if args.len() != 2 {
                        return Err(sequence_arity_error(
                            "`/`",
                            "two numbers",
                            args.len(),
                            node.span,
                        ));
                    }
                    Ok(evaluate_core_number(op_name, &args[0], env)?
                        / evaluate_core_number(op_name, &args[1], env)?)
                }
                "min" => args.iter().try_fold(f64::INFINITY, |acc, arg| {
                    Ok(acc.min(evaluate_core_number(op_name, arg, env)?))
                }),
                "max" => args.iter().try_fold(f64::NEG_INFINITY, |acc, arg| {
                    Ok(acc.max(evaluate_core_number(op_name, arg, env)?))
                }),
                "clamp" => {
                    if args.len() != 3 {
                        return Err(sequence_arity_error(
                            "`clamp`",
                            "value, min, and max",
                            args.len(),
                            node.span,
                        ));
                    }
                    let value = evaluate_core_number(op_name, &args[0], env)?;
                    let min = evaluate_core_number(op_name, &args[1], env)?;
                    let max = evaluate_core_number(op_name, &args[2], env)?;
                    Ok(value.max(min).min(max))
                }
                "lerp" => {
                    if args.len() != 3 {
                        return Err(sequence_arity_error(
                            "`lerp`",
                            "start, end, and t",
                            args.len(),
                            node.span,
                        ));
                    }
                    let start = evaluate_core_number(op_name, &args[0], env)?;
                    let end = evaluate_core_number(op_name, &args[1], env)?;
                    let t = evaluate_core_number(op_name, &args[2], env)?;
                    Ok(start + (end - start) * t)
                }
                "smoothstep" => {
                    if args.len() != 3 {
                        return Err(sequence_arity_error(
                            "`smoothstep`",
                            "edge0, edge1, and x",
                            args.len(),
                            node.span,
                        ));
                    }
                    let edge0 = evaluate_core_number(op_name, &args[0], env)?;
                    let edge1 = evaluate_core_number(op_name, &args[1], env)?;
                    let x = evaluate_core_number(op_name, &args[2], env)?;
                    if (edge0 - edge1).abs() <= f64::EPSILON {
                        return Err(sequence_type_mismatch_error(
                            "`smoothstep`",
                            "distinct edge values",
                            "equal edges",
                            node.span,
                        ));
                    }
                    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
                    Ok(t * t * (3.0 - 2.0 * t))
                }
                "abs" => unary_core_number_op(op_name, args, env, node.span, f64::abs),
                "sin" => unary_core_number_op(op_name, args, env, node.span, f64::sin),
                "cos" => unary_core_number_op(op_name, args, env, node.span, f64::cos),
                "tan" => unary_core_number_op(op_name, args, env, node.span, f64::tan),
                "atan" => unary_core_number_op(op_name, args, env, node.span, f64::atan),
                "atan2" => {
                    if args.len() != 2 {
                        return Err(sequence_arity_error(
                            "`atan2`",
                            "y and x",
                            args.len(),
                            node.span,
                        ));
                    }
                    Ok(evaluate_core_number(op_name, &args[0], env)?
                        .atan2(evaluate_core_number(op_name, &args[1], env)?))
                }
                "deg" => {
                    unary_core_number_op(op_name, args, env, node.span, |value| value.to_radians())
                }
                "deg->rad" => {
                    unary_core_number_op(op_name, args, env, node.span, |value| value.to_radians())
                }
                "rad" => {
                    unary_core_number_op(op_name, args, env, node.span, |value| value.to_degrees())
                }
                "rad->deg" => {
                    unary_core_number_op(op_name, args, env, node.span, |value| value.to_degrees())
                }
                "floor" => unary_core_number_op(op_name, args, env, node.span, f64::floor),
                "signed-pow" => {
                    binary_core_number_op(op_name, args, env, node.span, |value, exp| {
                        value.signum() * value.abs().powf(exp)
                    })
                }
                "hash01" => ternary_core_number_op(
                    op_name,
                    args,
                    env,
                    node.span,
                    ecky_deterministic::hash01,
                ),
                "hash-signed" => ternary_core_number_op(
                    op_name,
                    args,
                    env,
                    node.span,
                    ecky_deterministic::hash_signed,
                ),
                "noise2" => ternary_core_number_op(
                    op_name,
                    args,
                    env,
                    node.span,
                    ecky_deterministic::noise2,
                ),
                "voronoi2" => ternary_core_number_op(
                    op_name,
                    args,
                    env,
                    node.span,
                    ecky_deterministic::voronoi2,
                ),
                "cell-distance2" => ternary_core_number_op(
                    op_name,
                    args,
                    env,
                    node.span,
                    ecky_deterministic::cell_distance2,
                ),
                "fbm2" => {
                    if args.len() != 6 {
                        return Err(sequence_arity_error(
                            "`fbm2`",
                            "x, y, seed, octaves, lacunarity, and gain",
                            args.len(),
                            node.span,
                        ));
                    }
                    Ok(ecky_deterministic::fbm2(
                        evaluate_core_number(op_name, &args[0], env)?,
                        evaluate_core_number(op_name, &args[1], env)?,
                        evaluate_core_number(op_name, &args[2], env)?,
                        evaluate_core_number(op_name, &args[3], env)?,
                        evaluate_core_number(op_name, &args[4], env)?,
                        evaluate_core_number(op_name, &args[5], env)?,
                    ))
                }
                _ => Err(sequence_type_mismatch_error(
                    &format!("`{}`", op_name),
                    "number",
                    &node_actual_kind_label(node),
                    node.span,
                )),
            }
        }
        _ => Err(sequence_type_mismatch_error(
            &format!("`{}`", op_name),
            "number",
            &node_actual_kind_label(node),
            node.span,
        )),
    }
}

fn evaluate_core_stringish(
    op_name: &str,
    node: &CoreNode,
    env: &BTreeMap<String, CoreNode>,
) -> CoreResult<String> {
    match &node.kind {
        CoreNodeKind::Literal(CoreLiteral::Text(text)) => Ok(text.clone()),
        CoreNodeKind::Literal(CoreLiteral::Symbol(symbol)) => Ok(match symbol {
            CoreSymbol::Start => "start".to_string(),
            CoreSymbol::End => "end".to_string(),
            CoreSymbol::Xy => "xy".to_string(),
            CoreSymbol::Yz => "yz".to_string(),
            CoreSymbol::Xz => "xz".to_string(),
            CoreSymbol::Min => "min".to_string(),
            CoreSymbol::Center => "center".to_string(),
            CoreSymbol::Max => "max".to_string(),
        }),
        CoreNodeKind::Reference(CoreReference::Local(name)) => evaluate_core_stringish(
            op_name,
            env.get(name).ok_or_else(|| {
                sequence_callable_kind_error(
                    &format!("`{}`", op_name),
                    "bound local reference",
                    "unbound local",
                    node.span,
                )
            })?,
            env,
        ),
        CoreNodeKind::Let { bindings, body } => {
            let mut nested = env.clone();
            for binding in bindings {
                nested.insert(binding.name.clone(), binding.value.clone());
            }
            evaluate_core_stringish(op_name, body, &nested)
        }
        CoreNodeKind::If {
            condition,
            then_branch,
            else_branch,
        } => {
            if evaluate_core_boolean(op_name, condition, env)? {
                evaluate_core_stringish(op_name, then_branch, env)
            } else {
                evaluate_core_stringish(op_name, else_branch, env)
            }
        }
        _ => Err(sequence_type_mismatch_error(
            &format!("`{}`", op_name),
            "text",
            &node_actual_kind_label(node),
            node.span,
        )),
    }
}

fn compare_core_numbers(
    op_name: &str,
    args: &[CoreNode],
    env: &BTreeMap<String, CoreNode>,
    span: Option<SourceSpan>,
    compare: impl Fn(f64, f64) -> bool,
) -> CoreResult<bool> {
    if args.len() != 2 {
        return Err(sequence_arity_error(
            &format!("`{}`", op_name),
            "two numbers",
            args.len(),
            span,
        ));
    }
    Ok(compare(
        evaluate_core_number(op_name, &args[0], env)?,
        evaluate_core_number(op_name, &args[1], env)?,
    ))
}

fn unary_core_number_op(
    op_name: &str,
    args: &[CoreNode],
    env: &BTreeMap<String, CoreNode>,
    span: Option<SourceSpan>,
    op: impl Fn(f64) -> f64,
) -> CoreResult<f64> {
    if args.len() != 1 {
        return Err(sequence_arity_error(
            &format!("`{}`", op_name),
            "one number",
            args.len(),
            span,
        ));
    }
    Ok(op(evaluate_core_number(op_name, &args[0], env)?))
}

fn binary_core_number_op(
    op_name: &str,
    args: &[CoreNode],
    env: &BTreeMap<String, CoreNode>,
    span: Option<SourceSpan>,
    op: impl Fn(f64, f64) -> f64,
) -> CoreResult<f64> {
    if args.len() != 2 {
        return Err(sequence_arity_error(
            &format!("`{}`", op_name),
            "two numbers",
            args.len(),
            span,
        ));
    }
    Ok(op(
        evaluate_core_number(op_name, &args[0], env)?,
        evaluate_core_number(op_name, &args[1], env)?,
    ))
}

fn ternary_core_number_op(
    op_name: &str,
    args: &[CoreNode],
    env: &BTreeMap<String, CoreNode>,
    span: Option<SourceSpan>,
    op: impl Fn(f64, f64, f64) -> f64,
) -> CoreResult<f64> {
    if args.len() != 3 {
        return Err(sequence_arity_error(
            &format!("`{}`", op_name),
            "three numbers",
            args.len(),
            span,
        ));
    }
    Ok(op(
        evaluate_core_number(op_name, &args[0], env)?,
        evaluate_core_number(op_name, &args[1], env)?,
        evaluate_core_number(op_name, &args[2], env)?,
    ))
}

fn unary_core_number_predicate(
    op_name: &str,
    args: &[CoreNode],
    env: &BTreeMap<String, CoreNode>,
    span: Option<SourceSpan>,
    predicate: impl Fn(f64) -> bool,
) -> CoreResult<bool> {
    if args.len() != 1 {
        return Err(sequence_arity_error(
            &format!("`{}`", op_name),
            "one number",
            args.len(),
            span,
        ));
    }
    Ok(predicate(evaluate_core_number(op_name, &args[0], env)?))
}

fn number_literal_node(value: f64, next_node: &mut u64, span: Option<SourceSpan>) -> CoreNode {
    core_node_with_span(
        alloc_node_id(next_node),
        CoreNodeKind::Literal(CoreLiteral::Number(value)),
        CoreValueKind::Number,
        span,
    )
}

fn core_custom_operation_name(op: &CoreOperation) -> Option<&str> {
    match op {
        CoreOperation::Custom(name) => Some(name.as_str()),
        _ => None,
    }
}

fn sequence_arity_error(
    subject: &str,
    expected: &str,
    actual: usize,
    span: Option<SourceSpan>,
) -> CompilerError {
    let err = CompilerError::new(
        CompilerErrorKind::Parse,
        format!("{subject} expected {expected}, got {actual} argument(s)."),
    );
    if let Some(span) = span {
        err.with_span(span)
    } else {
        err
    }
}

fn sequence_callable_arity_error(
    subject: &str,
    expected: usize,
    actual: usize,
    span: Option<SourceSpan>,
) -> CompilerError {
    let err = CompilerError::new(
        CompilerErrorKind::TypeMismatch,
        format!("{subject} expected arity {expected}, got arity {actual}."),
    );
    if let Some(span) = span {
        err.with_span(span)
    } else {
        err
    }
}

fn sequence_type_mismatch_error(
    subject: &str,
    expected: &str,
    actual: &str,
    span: Option<SourceSpan>,
) -> CompilerError {
    let err = CompilerError::new(
        CompilerErrorKind::TypeMismatch,
        format!("{subject} expected {expected}, got {actual}."),
    );
    if let Some(span) = span {
        err.with_span(span)
    } else {
        err
    }
}

fn sequence_callable_kind_error(
    subject: &str,
    expected: &str,
    actual: &str,
    span: Option<SourceSpan>,
) -> CompilerError {
    let err = CompilerError::new(
        CompilerErrorKind::UnsupportedFeature,
        format!("{subject} expected {expected}, got {actual}."),
    );
    if let Some(span) = span {
        err.with_span(span)
    } else {
        err
    }
}

fn expr_actual_kind_label(value: &ExprKind) -> String {
    match value {
        ExprKind::Atom(atom) => match &atom.syn.ty {
            TokenType::BooleanLiteral(_) => "boolean".to_string(),
            TokenType::Number(_) => "number".to_string(),
            TokenType::StringLiteral(_) => "text".to_string(),
            TokenType::Identifier(_) | TokenType::Keyword(_) => "symbol".to_string(),
            other => format!("{:?}", other),
        },
        ExprKind::LambdaFunction(_) => "function".to_string(),
        ExprKind::List(_) | ExprKind::Vector(_) => "list".to_string(),
        ExprKind::If(_) => "conditional".to_string(),
        ExprKind::Let(_) => "let".to_string(),
        ExprKind::Begin(_) => "group".to_string(),
        ExprKind::Quote(_) => "quoted value".to_string(),
        ExprKind::Define(_) => "definition".to_string(),
        ExprKind::Return(_) => "return".to_string(),
        ExprKind::Macro(_) => "macro".to_string(),
        ExprKind::SyntaxRules(_) => "syntax-rules".to_string(),
        ExprKind::Set(_) => "set!".to_string(),
        ExprKind::Require(_) => "require".to_string(),
    }
}

fn node_actual_kind_label(node: &CoreNode) -> String {
    if node.value_kind != CoreValueKind::Any {
        return core_value_kind_label(node.value_kind).to_string();
    }
    match &node.kind {
        CoreNodeKind::Literal(CoreLiteral::Number(_)) => "number".to_string(),
        CoreNodeKind::Literal(CoreLiteral::Boolean(_)) => "boolean".to_string(),
        CoreNodeKind::Literal(CoreLiteral::Text(_)) => "text".to_string(),
        CoreNodeKind::Literal(CoreLiteral::Symbol(_)) => "symbol".to_string(),
        CoreNodeKind::Literal(CoreLiteral::Point2(_)) => "point2".to_string(),
        CoreNodeKind::Literal(CoreLiteral::Point3(_)) => "point3".to_string(),
        CoreNodeKind::Reference(_) => "reference".to_string(),
        CoreNodeKind::Build { .. } => "solid".to_string(),
        CoreNodeKind::Let { body, .. } => node_actual_kind_label(body),
        CoreNodeKind::If { .. } => "conditional".to_string(),
        CoreNodeKind::Call { op, .. } => core_custom_operation_name(op)
            .map(|name| format!("call `{}`", name))
            .unwrap_or_else(|| "call".to_string()),
        CoreNodeKind::Range { .. } => "list".to_string(),
        CoreNodeKind::Map { .. } => "list".to_string(),
        CoreNodeKind::Apply { op, .. } => core_custom_operation_name(op)
            .map(|name| format!("apply `{}`", name))
            .unwrap_or_else(|| "apply".to_string()),
        CoreNodeKind::List(_) => "list".to_string(),
        CoreNodeKind::Group(_) => "group".to_string(),
    }
}

fn core_value_kind_label(kind: CoreValueKind) -> &'static str {
    match kind {
        CoreValueKind::Any => "value",
        CoreValueKind::Number => "number",
        CoreValueKind::Boolean => "boolean",
        CoreValueKind::Text => "text",
        CoreValueKind::List => "list",
        CoreValueKind::Point2 => "point2",
        CoreValueKind::Point3 => "point3",
        CoreValueKind::Sketch => "sketch",
        CoreValueKind::Path => "path",
        CoreValueKind::Frame => "frame",
        CoreValueKind::Mesh => "mesh",
        CoreValueKind::Compound => "compound",
        CoreValueKind::Solid => "solid",
    }
}

fn infer_list_value_kind(items: &[CoreNode]) -> CoreValueKind {
    match items.first().map(|node| node.value_kind) {
        Some(CoreValueKind::Point2) => CoreValueKind::Point2,
        Some(CoreValueKind::Point3) => CoreValueKind::Point3,
        _ => CoreValueKind::List,
    }
}

fn parse_optional_integer_literal(value: &ExprKind, context: &str) -> CoreResult<Option<i64>> {
    if !matches!(value, ExprKind::Atom(atom) if matches!(atom.syn.ty, TokenType::Number(_))) {
        return Ok(None);
    }
    parse_integer_literal(value, context).map(Some)
}

fn parse_integer_literal(value: &ExprKind, context: &str) -> CoreResult<i64> {
    let number = expr_number_value(value, context)?;
    if number.fract().abs() > f64::EPSILON {
        return Err(CompilerError::new(
            CompilerErrorKind::TypeMismatch,
            format!("{} expected an integer, received {}.", context, number),
        )
        .with_span(expr_source_span(value).unwrap_or(SourceSpan::new(None, 0, 0))));
    }
    Ok(number as i64)
}

fn parse_expanded_let_node(
    bindings_expr: &ExprKind,
    body_expr: &ExprKind,
    next_node: &mut u64,
    param_ids: &BTreeMap<String, ParamId>,
    helpers: &ExpandedHelperMap,
    node_refs: &BTreeMap<String, NodeId>,
    local_names: &BTreeSet<String>,
    helper_stack: &BTreeSet<String>,
) -> CoreResult<(CoreNodeKind, CoreValueKind)> {
    let binding_items = expr_list_items(bindings_expr, "let bindings")?;
    let mut bindings = Vec::new();
    let mut nested_locals = local_names.clone();
    for binding in binding_items {
        let pair = expr_list_items(&binding, "let binding")?;
        if pair.len() != 2 {
            return Err(CompilerError::new(
                CompilerErrorKind::Parse,
                "Each `let` binding must be `(name expr)`.",
            ));
        }
        let name = expr_value_symbol_or_text(&pair[0], "let binding name")?;
        let value = parse_expanded_node(
            &pair[1],
            next_node,
            param_ids,
            helpers,
            node_refs,
            local_names,
            helper_stack,
        )?;
        bindings.push(CoreBinding {
            name: name.clone(),
            value,
        });
        nested_locals.insert(name);
    }
    let body = parse_expanded_node(
        body_expr,
        next_node,
        param_ids,
        helpers,
        node_refs,
        &nested_locals,
        helper_stack,
    )?;
    let value_kind = body.value_kind;
    Ok((
        CoreNodeKind::Let {
            bindings,
            body: Box::new(body),
        },
        value_kind,
    ))
}

fn parse_expanded_let_star_node(
    bindings_expr: &ExprKind,
    body_expr: &ExprKind,
    next_node: &mut u64,
    param_ids: &BTreeMap<String, ParamId>,
    helpers: &ExpandedHelperMap,
    node_refs: &BTreeMap<String, NodeId>,
    local_names: &BTreeSet<String>,
    helper_stack: &BTreeSet<String>,
) -> CoreResult<(CoreNodeKind, CoreValueKind)> {
    let binding_items = expr_list_items(bindings_expr, "let* bindings")?;
    let body = build_expanded_let_star_body(
        &binding_items,
        body_expr,
        next_node,
        param_ids,
        helpers,
        node_refs,
        local_names,
        helper_stack,
    )?;
    Ok((body.kind, body.value_kind))
}

fn build_expanded_let_star_body(
    bindings: &[ExprKind],
    body_expr: &ExprKind,
    next_node: &mut u64,
    param_ids: &BTreeMap<String, ParamId>,
    helpers: &ExpandedHelperMap,
    node_refs: &BTreeMap<String, NodeId>,
    local_names: &BTreeSet<String>,
    helper_stack: &BTreeSet<String>,
) -> CoreResult<CoreNode> {
    let Some((first, rest)) = bindings.split_first() else {
        return parse_expanded_node(
            body_expr,
            next_node,
            param_ids,
            helpers,
            node_refs,
            local_names,
            helper_stack,
        );
    };
    let pair = expr_list_items(first, "let* binding")?;
    if pair.len() != 2 {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            "Each `let*` binding must be `(name expr)`.",
        ));
    }
    let name = expr_value_symbol_or_text(&pair[0], "let* binding name")?;
    let value = parse_expanded_node(
        &pair[1],
        next_node,
        param_ids,
        helpers,
        node_refs,
        local_names,
        helper_stack,
    )?;
    let mut nested_locals = local_names.clone();
    nested_locals.insert(name.clone());
    let body = build_expanded_let_star_body(
        rest,
        body_expr,
        next_node,
        param_ids,
        helpers,
        node_refs,
        &nested_locals,
        helper_stack,
    )?;
    let value_kind = body.value_kind;
    Ok(core_node_with_span(
        alloc_node_id(next_node),
        CoreNodeKind::Let {
            bindings: vec![CoreBinding { name, value }],
            body: Box::new(body),
        },
        value_kind,
        expr_source_span(body_expr),
    ))
}

fn parse_expanded_typed_hole_call(
    args: &[ExprKind],
    next_node: &mut u64,
) -> CoreResult<(CoreNodeKind, CoreValueKind)> {
    let mut type_name = None;
    let mut goal = None;
    let mut index = 0usize;

    while index < args.len() {
        let key = normalize_keyword(&expr_name(&args[index])?);
        let value = args.get(index + 1).ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Parse,
                format!("Typed hole option `{}` missing value.", key),
            )
        })?;
        match key.as_str() {
            ":type" => type_name = Some(expr_value_symbol_or_text(value, "hole type")?),
            ":goal" => goal = Some(expr_value_symbol_or_text(value, "hole goal")?),
            other => {
                return Err(CompilerError::new(
                    CompilerErrorKind::UnsupportedFeature,
                    format!("Unsupported typed hole option `{}`.", other),
                ))
            }
        }
        index += 2;
    }

    typed_hole_call(type_name, goal, next_node)
}

fn parse_expanded_build_node(
    items: &[ExprKind],
    next_node: &mut u64,
    param_ids: &BTreeMap<String, ParamId>,
    helpers: &ExpandedHelperMap,
    local_names: &BTreeSet<String>,
    helper_stack: &BTreeSet<String>,
) -> CoreResult<CoreNodeKind> {
    if items.len() < 2 {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            "`build` expects shape bindings and a result.",
        ));
    }
    let mut bindings = Vec::new();
    let mut seen = BTreeMap::new();
    let mut result = None;
    for form in items.iter().skip(1) {
        let stmt = expr_list_items(form, "build statement")?;
        let head = expr_name(stmt.first().ok_or_else(|| {
            CompilerError::new(CompilerErrorKind::Parse, "Empty build statement.")
        })?)?;
        match head.as_str() {
            "shape" => {
                if result.is_some() {
                    return Err(CompilerError::new(
                        CompilerErrorKind::Parse,
                        "`build` cannot define shapes after `(result ...)`.",
                    ));
                }
                if stmt.len() != 3 {
                    return Err(CompilerError::new(
                        CompilerErrorKind::Parse,
                        "`shape` expects a name and expression.",
                    ));
                }
                let name = expr_value_symbol_or_text(&stmt[1], "shape name")?;
                if seen.contains_key(&name) {
                    return Err(CompilerError::new(
                        CompilerErrorKind::Parse,
                        format!("`build` cannot rebind shape `{}`.", name),
                    ));
                }
                let value = parse_expanded_node(
                    &stmt[2],
                    next_node,
                    param_ids,
                    helpers,
                    &seen,
                    local_names,
                    helper_stack,
                )?;
                seen.insert(name.clone(), value.id);
                bindings.push(CoreShapeBinding { name, value });
            }
            "result" => {
                if result.is_some() {
                    return Err(CompilerError::new(
                        CompilerErrorKind::Parse,
                        "`build` requires exactly one `(result ...)` clause.",
                    ));
                }
                if stmt.len() != 2 {
                    return Err(CompilerError::new(
                        CompilerErrorKind::Parse,
                        "`result` expects exactly one expression.",
                    ));
                }
                result = Some(Box::new(parse_expanded_node(
                    &stmt[1],
                    next_node,
                    param_ids,
                    helpers,
                    &seen,
                    local_names,
                    helper_stack,
                )?));
            }
            other => {
                return Err(CompilerError::new(
                    CompilerErrorKind::UnsupportedFeature,
                    format!("Unsupported `build` clause `{}`.", other),
                ))
            }
        }
    }
    let result = result.ok_or_else(|| {
        CompilerError::new(
            CompilerErrorKind::Parse,
            "`build` requires exactly one `(result ...)` clause.",
        )
    })?;
    Ok(CoreNodeKind::Build { bindings, result })
}

#[doc(hidden)]
pub fn expr_list_items(value: &ExprKind, context: &str) -> CoreResult<Vec<ExprKind>> {
    match value {
        ExprKind::List(list) => Ok(list.args.iter().cloned().collect()),
        ExprKind::Vector(vector) => Ok(vector.args.iter().cloned().collect()),
        other => Err(CompilerError::new(
            CompilerErrorKind::TypeMismatch,
            format!("{} expected a list, received {:?}", context, other),
        )),
    }
}

fn expr_name(value: &ExprKind) -> CoreResult<String> {
    match value {
        ExprKind::Atom(atom) => match &atom.syn.ty {
            TokenType::Identifier(name) | TokenType::Keyword(name) => Ok(name.to_string()),
            TokenType::StringLiteral(text) => Ok(text.to_string()),
            other => Err(CompilerError::new(
                CompilerErrorKind::TypeMismatch,
                format!("Expected symbol, received {:?}", other),
            )),
        },
        other => Err(CompilerError::new(
            CompilerErrorKind::TypeMismatch,
            format!("Expected symbol, received {:?}", other),
        )),
    }
}

fn normalize_hygienic_op_name(name: &str) -> String {
    name.rsplit("__%#__").next().unwrap_or(name).to_string()
}

#[doc(hidden)]
pub fn expr_identifier(value: &ExprKind) -> Option<String> {
    match value {
        ExprKind::Atom(atom) => match &atom.syn.ty {
            TokenType::Identifier(name) => Some(name.to_string()),
            _ => None,
        },
        _ => None,
    }
}

fn expr_value_symbol_or_text(value: &ExprKind, context: &str) -> CoreResult<String> {
    match value {
        ExprKind::Atom(atom) => match &atom.syn.ty {
            TokenType::Identifier(name) | TokenType::Keyword(name) => Ok(name.to_string()),
            TokenType::StringLiteral(text) => Ok(text.to_string()),
            other => Err(CompilerError::new(
                CompilerErrorKind::TypeMismatch,
                format!("{} expected symbol or text, received {:?}", context, other),
            )),
        },
        other => Err(CompilerError::new(
            CompilerErrorKind::TypeMismatch,
            format!("{} expected symbol or text, received {:?}", context, other),
        )),
    }
}

fn expr_number_value(value: &ExprKind, context: &str) -> CoreResult<f64> {
    expr_numeric_literal(value)
        .map(|(number, _)| number)
        .ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::TypeMismatch,
                format!("{} expected a number, received {:?}", context, value),
            )
        })
}

fn expr_numeric_literal(value: &ExprKind) -> Option<(f64, Option<&'static str>)> {
    match value {
        ExprKind::Atom(atom) => match &atom.syn.ty {
            TokenType::Number(number) => {
                parse_numeric_text_with_optional_unit(&number.resolve().to_string())
            }
            TokenType::Identifier(name) | TokenType::Keyword(name) => {
                parse_numeric_text_with_optional_unit(&name.to_string())
            }
            _ => None,
        },
        _ => None,
    }
}

fn expr_bool_value(value: &ExprKind, context: &str) -> CoreResult<bool> {
    match value {
        ExprKind::Atom(atom) => match &atom.syn.ty {
            TokenType::BooleanLiteral(flag) => Ok(*flag),
            TokenType::Identifier(name) if name.to_string() == "true" => Ok(true),
            TokenType::Identifier(name) if name.to_string() == "false" => Ok(false),
            other => Err(CompilerError::new(
                CompilerErrorKind::TypeMismatch,
                format!("{} expected a boolean, received {:?}", context, other),
            )),
        },
        other => Err(CompilerError::new(
            CompilerErrorKind::TypeMismatch,
            format!("{} expected a boolean, received {:?}", context, other),
        )),
    }
}

fn is_point_literal_expr(items: &[ExprKind]) -> bool {
    matches!(items.len(), 2 | 3)
        && items
            .iter()
            .all(|item| expr_numeric_literal(item).is_some())
}

fn visit_runtime_source_tokens(source: &str, mut visit: impl FnMut(&str)) {
    let mut token_start = None;
    let mut in_string = false;
    let mut escaped = false;
    let mut in_comment = false;

    let flush = |token_start: &mut Option<usize>, token_end: usize, visit: &mut dyn FnMut(&str)| {
        if let Some(start) = token_start.take() {
            if start < token_end {
                visit(&source[start..token_end]);
            }
        }
    };

    for (offset, ch) in source.char_indices() {
        if in_comment {
            if ch == '\n' {
                in_comment = false;
            }
            continue;
        }

        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }

        match ch {
            ';' => {
                flush(&mut token_start, offset, &mut visit);
                in_comment = true;
            }
            '"' => {
                flush(&mut token_start, offset, &mut visit);
                in_string = true;
            }
            '(' | ')' | '[' | ']' | '\'' | '`' | ',' => {
                flush(&mut token_start, offset, &mut visit);
            }
            ch if ch.is_whitespace() => {
                flush(&mut token_start, offset, &mut visit);
            }
            _ => {
                token_start.get_or_insert(offset);
            }
        }
    }

    flush(&mut token_start, source.len(), &mut visit);
}

fn seed_symbol_bindings(engine: &mut steel_core::steel_vm::engine::Engine, source: &str) {
    let binding_re =
        Regex::new(r#"\((number|toggle|select|image|part|shape|tag-vertex|tag-face|tag-edge|tag-edges)\s+([A-Za-z][A-Za-z0-9_-]*)"#)
            .expect("binding regex");
    for capture in binding_re.captures_iter(source) {
        if let Some(name) = capture.get(2).map(|m| m.as_str()) {
            engine.register_value(name, SteelVal::SymbolV(name.into()));
        }
    }
    visit_runtime_source_tokens(source, |token| {
        if parse_suffixed_unit_literal(token).is_some() {
            let name = token;
            engine.register_value(name, SteelVal::SymbolV(name.into()));
        }
    });
}

fn compiler_error(kind: CompilerErrorKind, err: impl std::fmt::Display) -> CompilerError {
    CompilerError::new(kind, err.to_string())
}

fn should_fallback_to_legacy(source: &str, err: &CompilerError) -> bool {
    let message = err.message.to_lowercase();
    !source.contains("(require ")
        && !source.contains("(define ")
        && !source.contains("(lambda ")
        && !source.contains("(define-syntax ")
        && !message.contains("set!")
        && !message.contains("blocked")
        && !message.contains("before steel lowering")
        && !message.contains("source budget")
}

fn parse_program(value: &SteelVal) -> CoreResult<CoreProgram> {
    let forms = list_items(value, "model root")?;
    let head = symbol_name(forms.first().ok_or_else(|| {
        CompilerError::new(
            CompilerErrorKind::Parse,
            "Steel source returned an empty list.",
        )
    })?)?;
    if head != "model" {
        return Err(CompilerError::new(
            CompilerErrorKind::TypeMismatch,
            "Steel source must evaluate to `(model ...)` or bind `model-root` to one.",
        ));
    }

    let mut metadata = BTreeMap::new();
    let mut params = Vec::new();
    let mut pending_relations = Vec::new();
    let mut raw_parts = Vec::new();
    let mut part_spellings: BTreeMap<usize, String> = BTreeMap::new();
    let mut next_param = 1u64;
    let mut next_part = 1u64;
    let mut next_node = 1u64;
    let mut analyses = Vec::new();
    let mut feature_decls = BTreeMap::new();
    let mut verify_clauses = Vec::new();
    let mut selector_tags = Vec::new();
    let mut preview_views = Vec::new();
    let mut next_analysis = 1u64;
    let mut next_analysis_clause = 1u64;

    for form in forms.into_iter().skip(1) {
        let items = list_items(&form, "model clause")?;
        let clause =
            symbol_name(items.first().ok_or_else(|| {
                CompilerError::new(CompilerErrorKind::Parse, "Empty model clause.")
            })?)?;
        match clause.as_str() {
            "params" => {
                let (mut parsed_params, mut parsed_relations) =
                    parse_params_clause(&items, &mut next_param)?;
                params.append(&mut parsed_params);
                pending_relations.append(&mut parsed_relations);
            }
            "verify" => verify_clauses.push(parse_verify_clause(&items)?),
            "tag-vertex" | "tag-face" | "tag-edge" | "tag-edges" => {
                selector_tags.push(parse_selector_tag_decl(&items)?)
            }
            "view" => preview_views.push(parse_preview_view_decl(&items)?),
            "analysis" => analyses.push(parse_analysis_decl(
                &items,
                &mut next_analysis,
                &mut next_analysis_clause,
            )?),
            "part" | "feature" => {
                part_spellings.insert(raw_parts.len(), clause.to_string());
                raw_parts.push(items);
            }
            "meta" => {
                let (key, value) = parse_meta_clause(&items)?;
                insert_model_metadata(&mut metadata, key, value)?;
            }
            "map" | "range" => return Err(model_level_sequence_form_error(&clause)),
            other => {
                return Err(CompilerError::new(
                    CompilerErrorKind::UnsupportedFeature,
                    format!("Unsupported top-level model clause `{}`.", other),
                ))
            }
        }
    }

    if raw_parts.is_empty() {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            "Steel model needs at least one `(part ...)` clause.",
        ));
    }

    let param_ids = params
        .iter()
        .map(|param| (param.key.clone(), param.id))
        .collect::<BTreeMap<_, _>>();
    let mut constraints = resolve_relation_constraints(&mut params, pending_relations)?;
    constraints.verify_clauses = verify_clauses;
    let mut parts = Vec::new();
    let mut part_components: BTreeMap<String, ComponentClause> = BTreeMap::new();
    for (clause_idx, part_clause) in raw_parts.iter().enumerate() {
        let clause_name =
            symbol_name(part_clause.first().ok_or_else(|| {
                CompilerError::new(CompilerErrorKind::Parse, "Empty model clause.")
            })?)?;
        let spelling = part_spellings
            .get(&clause_idx)
            .map(|s| s.as_str())
            .unwrap_or(clause_name.as_str());
        match clause_name.as_str() {
            "part" => {
                let part =
                    parse_part_decl(part_clause, &mut next_part, &mut next_node, &param_ids)?;
                part_components.insert(
                    part.key.clone(),
                    ComponentClause {
                        role: ComponentRole::Output,
                        spelling: spelling.to_string(),
                    },
                );
                parts.push(part);
            }
            "feature" => {
                let (part, decl) =
                    parse_feature_decl(part_clause, &mut next_part, &mut next_node, &param_ids)?;
                part_components.insert(
                    part.key.clone(),
                    ComponentClause {
                        role: ComponentRole::Output,
                        spelling: spelling.to_string(),
                    },
                );
                feature_decls.insert(part.key.clone(), decl);
                parts.push(part);
            }
            _ => {
                return Err(CompilerError::new(
                    CompilerErrorKind::UnsupportedFeature,
                    format!("Unsupported top-level model clause `{}`.", clause_name),
                ))
            }
        }
    }

    if parts.is_empty() {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            "Steel model needs at least one `(part ...)` clause.",
        ));
    }

    // Component clause tagging (role + spelling) stays on the parse-layer clauses;
    // emit derives part/feature spelling from per-program feature_decls. No global state.
    let _ = part_components;

    Ok(CoreProgram::new(ProgramId::new(1), params, parts)
        .with_metadata(metadata)
        .with_analyses(analyses)
        .with_feature_decls(feature_decls)
        .with_selector_tags(selector_tags)
        .with_preview_views(preview_views)
        .with_constraints(constraints))
}

fn parse_meta_clause(items: &[SteelVal]) -> CoreResult<(String, CoreMetadataValue)> {
    if items.len() != 3 {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            "`meta` expects exactly one key and one literal value.",
        ));
    }
    let key = normalize_keyword(&value_symbol_or_text(&items[1], "meta key")?);
    let value = match &items[2] {
        SteelVal::BoolV(value) => CoreMetadataValue::Boolean(*value),
        SteelVal::IntV(_) | SteelVal::NumV(_) => {
            CoreMetadataValue::Number(number_value(&items[2], "meta value")?)
        }
        SteelVal::StringV(value) => CoreMetadataValue::Text(value.to_string()),
        SteelVal::SymbolV(value) => {
            let value = value.to_string();
            if let Some((number, _)) = parse_numeric_text_with_optional_unit(&value) {
                CoreMetadataValue::Number(number)
            } else {
                CoreMetadataValue::Symbol(normalize_keyword(&value))
            }
        }
        other => {
            return Err(CompilerError::new(
                CompilerErrorKind::TypeMismatch,
                format!("meta value must be a literal, received {:?}.", other),
            ))
        }
    };
    Ok((key, value))
}

fn parse_verify_clause(items: &[SteelVal]) -> CoreResult<CoreVerifyClause> {
    let mut sections = BTreeMap::new();
    let mut keyword_when: Option<&SteelVal> = None;
    let mut idx = 1;
    while idx < items.len() {
        let value = &items[idx];
        if let Some(keyword) = symbol_name(value)
            .ok()
            .map(|name| normalize_keyword(&name))
            .and_then(|name| name.strip_prefix(':').map(str::to_string))
        {
            if keyword == "when" {
                let expr = items.get(idx + 1).ok_or_else(|| {
                    CompilerError::new(
                        CompilerErrorKind::Parse,
                        "Verify `:when` keyword expects a condition expression.",
                    )
                })?;
                if keyword_when.is_some() || sections.contains_key("when") {
                    return Err(CompilerError::new(
                        CompilerErrorKind::Parse,
                        "Duplicate verify section `when`.",
                    ));
                }
                keyword_when = Some(expr);
                idx += 2;
                continue;
            }
            return Err(CompilerError::new(
                CompilerErrorKind::Parse,
                format!("Unknown verify keyword `:{keyword}`."),
            ));
        }
        let section_items = list_items(value, "verify section")?;
        let name = symbol_name(section_items.first().ok_or_else(|| {
            CompilerError::new(CompilerErrorKind::Parse, "Verify section is empty.")
        })?)?;
        if !matches!(
            name.as_str(),
            "tag" | "intent" | "severity" | "when" | "metric" | "expect"
        ) {
            return Err(CompilerError::new(
                CompilerErrorKind::Parse,
                format!("Unknown verify section `{name}`."),
            ));
        }
        if (name == "when" && keyword_when.is_some())
            || sections.insert(name.clone(), value).is_some()
        {
            return Err(CompilerError::new(
                CompilerErrorKind::Parse,
                format!("Duplicate verify section `{name}`."),
            ));
        }
        idx += 1;
    }
    let required = |name: &str| {
        sections.get(name).copied().ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Parse,
                format!("Verify clause requires `({name} ...)`."),
            )
        })
    };
    let when = if let Some(expr) = keyword_when {
        Some(CoreVerifySection {
            items: vec![parse_verify_value(expr)?],
        })
    } else {
        sections
            .get("when")
            .map(|value| parse_verify_section(value, "when"))
            .transpose()?
    };
    Ok(CoreVerifyClause {
        tag: parse_verify_section(required("tag")?, "tag")?,
        intent: sections
            .get("intent")
            .map(|value| parse_verify_section(value, "intent"))
            .transpose()?,
        severity: sections
            .get("severity")
            .map(|value| parse_verify_section(value, "severity"))
            .transpose()?,
        when,
        metric: parse_verify_section(required("metric")?, "metric")?,
        expect: parse_verify_section(required("expect")?, "expect")?,
    })
}

fn parse_selector_tag_decl(items: &[SteelVal]) -> CoreResult<CoreSelectorTagDecl> {
    if items.len() < 5 {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            "`tag-vertex`/`tag-face`/`tag-edges` expects a name, selector keyword/value, and target shape.",
        ));
    }
    let clause = symbol_name(items.first().ok_or_else(|| {
        CompilerError::new(CompilerErrorKind::Parse, "Empty selector tag clause.")
    })?)?;
    let name = value_symbol_or_text(&items[1], "selector tag name")?;
    let keyword = symbol_name(&items[2])
        .ok()
        .map(|name| normalize_keyword(&name))
        .ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Parse,
                "Selector tag keyword must be `:vertex`, `:face`, `:faces`, `:edge`, or `:edges`.",
            )
        })?;
    let kind = match (clause.as_str(), keyword.as_str()) {
        ("tag-vertex", ":vertex") => CoreSelectorTagKind::Vertex,
        ("tag-face", ":face" | ":faces") => CoreSelectorTagKind::Face,
        ("tag-edge" | "tag-edges", ":edge" | ":edges") => CoreSelectorTagKind::Edge,
        ("tag-vertex", _) => {
            return Err(CompilerError::new(
                CompilerErrorKind::Parse,
                "`tag-vertex` requires `:vertex`.",
            ))
        }
        ("tag-face", _) => {
            return Err(CompilerError::new(
                CompilerErrorKind::Parse,
                "`tag-face` requires `:face` or `:faces`.",
            ))
        }
        ("tag-edge" | "tag-edges", _) => {
            return Err(CompilerError::new(
                CompilerErrorKind::Parse,
                "`tag-edge`/`tag-edges` requires `:edge` or `:edges`.",
            ))
        }
        _ => CoreSelectorTagKind::Face,
    };
    Ok(CoreSelectorTagDecl {
        name,
        kind,
        authored_selector: value_symbol_or_text(&items[3], "selector tag selector")?,
        target: value_symbol_or_text(&items[4], "selector tag target")?,
    })
}

fn parse_preview_view_decl(items: &[SteelVal]) -> CoreResult<CorePreviewViewDecl> {
    if items.len() < 3 {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            "`view` expects a name and at least one `(offset-part ...)` item.",
        ));
    }
    let name = value_symbol_or_text(&items[1], "view name")?;
    let mut part_offsets = Vec::new();
    for item in items.iter().skip(2) {
        let offset_items = list_items(item, "view item")?;
        let clause =
            symbol_name(offset_items.first().ok_or_else(|| {
                CompilerError::new(CompilerErrorKind::Parse, "Empty view item.")
            })?)?;
        if clause != "offset-part" || offset_items.len() != 5 {
            return Err(CompilerError::new(
                CompilerErrorKind::Parse,
                "`view` items must be `(offset-part <part> dx dy dz)`.",
            ));
        }
        part_offsets.push(CorePreviewPartOffset {
            part_key: value_symbol_or_text(&offset_items[1], "offset-part part")?,
            dx: number_value(&offset_items[2], "offset-part dx")?,
            dy: number_value(&offset_items[3], "offset-part dy")?,
            dz: number_value(&offset_items[4], "offset-part dz")?,
        });
    }
    Ok(CorePreviewViewDecl { name, part_offsets })
}

fn parse_verify_section(value: &SteelVal, expected: &str) -> CoreResult<CoreVerifySection> {
    let items = list_items(value, "verify section")?;
    let name = symbol_name(items.first().ok_or_else(|| {
        CompilerError::new(
            CompilerErrorKind::Parse,
            format!("Verify `{expected}` section is empty."),
        )
    })?)?;
    if name != expected {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            format!("Verify clause expected `({expected} ...)`, found `({name} ...)`."),
        ));
    }

    Ok(CoreVerifySection {
        items: items[1..]
            .iter()
            .map(parse_verify_value)
            .collect::<CoreResult<Vec<_>>>()?,
    })
}

fn parse_verify_value(value: &SteelVal) -> CoreResult<CoreVerifyValue> {
    match value {
        SteelVal::SymbolV(symbol) => Ok(CoreVerifyValue::Symbol(symbol.to_string())),
        SteelVal::StringV(text) => Ok(CoreVerifyValue::Text(text.to_string())),
        SteelVal::IntV(number) => Ok(CoreVerifyValue::Number(*number as f64)),
        SteelVal::NumV(number) => Ok(CoreVerifyValue::Number(*number)),
        SteelVal::BoolV(flag) => Ok(CoreVerifyValue::Boolean(*flag)),
        SteelVal::ListV(_) | SteelVal::VectorV(_) => Ok(CoreVerifyValue::List(
            list_items(value, "verify list")?
                .iter()
                .map(parse_verify_value)
                .collect::<CoreResult<Vec<_>>>()?,
        )),
        other => Err(CompilerError::new(
            CompilerErrorKind::TypeMismatch,
            format!(
                "verify value expected literal or list, received {:?}",
                other
            ),
        )),
    }
}

fn parse_params_clause(
    items: &[SteelVal],
    next_param: &mut u64,
) -> CoreResult<(Vec<CoreParameter>, Vec<PendingRelationConstraint>)> {
    let mut params = Vec::new();
    let mut relations = Vec::new();
    let mut index = 1usize;
    while index < items.len() {
        let clause_name = symbol_name(&items[index])
            .ok()
            .map(|name| normalize_keyword(&name));
        if clause_name.as_deref() == Some(":relations") {
            let relation_values = list_items(
                items.get(index + 1).ok_or_else(|| {
                    CompilerError::new(
                        CompilerErrorKind::Parse,
                        "`:relations` missing value in params clause.",
                    )
                })?,
                "param relations",
            )?;
            for relation in relation_values {
                relations.push(parse_relation_constraint(&relation)?);
            }
            index += 2;
            continue;
        }

        let decl = items.get(index).ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Parse,
                "Param declaration missing in params clause.",
            )
        })?;
        params.push(parse_param_decl(decl, next_param)?);
        index += 1;
    }
    Ok((params, relations))
}

fn parse_relation_constraint(value: &SteelVal) -> CoreResult<PendingRelationConstraint> {
    let items = list_items(value, "relation constraint")?;
    if items.len() != 3 {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            "Relation constraint must be `(< a b)`, `(<= a b)`, `(> a b)`, or `(>= a b)`.",
        ));
    }
    let operator = parse_relation_operator_from_symbol(&symbol_name(&items[0]).map_err(|_| {
        CompilerError::new(
            CompilerErrorKind::Parse,
            "Relation operator must be one of `<`, `<=`, `>`, `>=`.",
        )
    })?)?;
    Ok(PendingRelationConstraint {
        operator,
        left: parse_relation_operand(&items[1])?,
        right: parse_relation_operand(&items[2])?,
    })
}

fn parse_relation_operand(value: &SteelVal) -> CoreResult<PendingRelationOperand> {
    if steel_numeric_literal(value).is_some() {
        return Ok(PendingRelationOperand::Number(number_value(
            value,
            "relation operand",
        )?));
    }
    if let Ok(items) = list_items(value, "relation expression") {
        let head = items.first().ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Parse,
                "Relation expression cannot be empty.",
            )
        })?;
        let op_name = symbol_name(head)?;
        let op = parse_relation_expr_op(op_name.trim(), items.len().saturating_sub(1))?;
        let args = items
            .iter()
            .skip(1)
            .map(parse_relation_operand)
            .collect::<CoreResult<Vec<_>>>()?;
        return Ok(PendingRelationOperand::Expr { op, args });
    }
    Ok(PendingRelationOperand::ParameterKey(value_symbol_or_text(
        value,
        "relation operand",
    )?))
}

fn parse_param_decl(value: &SteelVal, next_param: &mut u64) -> CoreResult<CoreParameter> {
    let items = list_items(value, "param declaration")?;
    let kind_name = symbol_name(items.first().ok_or_else(|| {
        CompilerError::new(CompilerErrorKind::Parse, "Empty param declaration.")
    })?)?;
    if items.len() < 3 {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            format!(
                "Param declaration `{}` needs a key and default value.",
                kind_name
            ),
        ));
    }
    let key = value_symbol_or_text(&items[1], "param key")?;
    let inferred_default_unit = steel_numeric_literal(&items[2]).and_then(|(_, unit)| unit);
    let default_value = match kind_name.as_str() {
        "number" => CoreParameterValue::Number(number_value(&items[2], "number default")?),
        "toggle" => CoreParameterValue::Boolean(bool_value(&items[2], "toggle default")?),
        "select" => CoreParameterValue::Choice(value_symbol_or_text(&items[2], "select default")?),
        "image" => CoreParameterValue::Image(value_symbol_or_text(&items[2], "image default")?),
        other => {
            return Err(CompilerError::new(
                CompilerErrorKind::UnsupportedFeature,
                format!("Unsupported param kind `{}`.", other),
            ))
        }
    };

    let mut constraints = CoreParameterConstraints::default();
    let mut label = humanize(&key);
    let mut frozen = false;
    if kind_name == "number" {
        constraints.unit = inferred_default_unit.map(str::to_string);
    }

    let mut index = 3usize;
    while index < items.len() {
        let key_name = normalize_keyword(&symbol_name(&items[index])?);
        match key_name.as_str() {
            ":label" => {
                label = value_symbol_or_text(
                    items.get(index + 1).ok_or_else(|| {
                        CompilerError::new(CompilerErrorKind::Parse, "`:label` missing value.")
                    })?,
                    "param label",
                )?;
                index += 2;
            }
            ":min" => {
                let value = items.get(index + 1).ok_or_else(|| {
                    CompilerError::new(CompilerErrorKind::Parse, "`:min` missing value.")
                })?;
                constraints.min = Some(number_value(value, "param min")?);
                if constraints.unit.is_none() {
                    constraints.unit =
                        steel_numeric_literal(value).and_then(|(_, unit)| unit.map(str::to_string));
                }
                index += 2;
            }
            ":max" => {
                let value = items.get(index + 1).ok_or_else(|| {
                    CompilerError::new(CompilerErrorKind::Parse, "`:max` missing value.")
                })?;
                constraints.max = Some(number_value(value, "param max")?);
                if constraints.unit.is_none() {
                    constraints.unit =
                        steel_numeric_literal(value).and_then(|(_, unit)| unit.map(str::to_string));
                }
                index += 2;
            }
            ":step" => {
                let value = items.get(index + 1).ok_or_else(|| {
                    CompilerError::new(CompilerErrorKind::Parse, "`:step` missing value.")
                })?;
                constraints.step = Some(number_value(value, "param step")?);
                if constraints.unit.is_none() {
                    constraints.unit =
                        steel_numeric_literal(value).and_then(|(_, unit)| unit.map(str::to_string));
                }
                index += 2;
            }
            ":unit" => {
                constraints.unit = Some(parse_param_unit(items.get(index + 1).ok_or_else(
                    || CompilerError::new(CompilerErrorKind::Parse, "`:unit` missing value."),
                )?)?);
                index += 2;
            }
            ":frozen" => {
                frozen = bool_value(
                    items.get(index + 1).ok_or_else(|| {
                        CompilerError::new(CompilerErrorKind::Parse, "`:frozen` missing value.")
                    })?,
                    "param frozen",
                )?;
                index += 2;
            }
            ":options" => {
                let option_values = list_items(
                    items.get(index + 1).ok_or_else(|| {
                        CompilerError::new(CompilerErrorKind::Parse, "`:options` missing value.")
                    })?,
                    "select options",
                )?;
                constraints.choices = option_values
                    .iter()
                    .map(parse_choice)
                    .collect::<CoreResult<Vec<_>>>()?;
                index += 2;
            }
            other => {
                return Err(CompilerError::new(
                    CompilerErrorKind::UnsupportedFeature,
                    format!("Unsupported param option `{}`.", other),
                ))
            }
        }
    }

    let kind = match kind_name.as_str() {
        "number" => CoreParameterKind::Number,
        "toggle" => CoreParameterKind::Boolean,
        "select" => CoreParameterKind::Choice,
        "image" => CoreParameterKind::Image,
        _ => unreachable!(),
    };

    let param = CoreParameter {
        id: ParamId::new(*next_param),
        key,
        label,
        kind,
        default_value,
        frozen,
        constraints,
    };
    *next_param += 1;
    Ok(param)
}

fn parse_param_unit(value: &SteelVal) -> CoreResult<String> {
    parse_param_unit_name(value_symbol_or_text(value, "param unit")?)
}

fn parse_param_unit_name(unit: String) -> CoreResult<String> {
    match unit.as_str() {
        "length" | "mm" | "angle" | "ratio" | "count" | "text" | "N" | "MPa" | "kg-per-m3"
        | "kg-per-mm3" => Ok(unit),
        other => Err(CompilerError::new(
            CompilerErrorKind::UnsupportedFeature,
            format!("Unsupported param unit `{}`.", other),
        )),
    }
}

fn parse_choice(value: &SteelVal) -> CoreResult<crate::core_ir::CoreChoice> {
    let items = list_items(value, "select option")?;
    if items.len() != 2 {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            "Select options must be `(label value)` pairs.",
        ));
    }
    Ok(crate::core_ir::CoreChoice {
        label: value_symbol_or_text(&items[0], "option label")?,
        value: if steel_numeric_literal(&items[1]).is_some() {
            CoreParameterValue::Number(number_value(&items[1], "option number")?)
        } else {
            CoreParameterValue::Choice(value_symbol_or_text(&items[1], "option value")?)
        },
    })
}

fn parse_part_decl(
    items: &[SteelVal],
    next_part: &mut u64,
    next_node: &mut u64,
    param_ids: &BTreeMap<String, ParamId>,
) -> CoreResult<CorePart> {
    if items.len() < 3 {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            "Each `(part ...)` needs an id and expression.",
        ));
    }
    let key = value_symbol_or_text(&items[1], "part id")?;
    let (label, expr_value) =
        if items.len() >= 4 && matches!(&items[2], SteelVal::StringV(_) | SteelVal::SymbolV(_)) {
            (value_symbol_or_text(&items[2], "part label")?, &items[3])
        } else {
            (humanize(&key), &items[2])
        };
    let root = parse_node(
        expr_value,
        next_node,
        param_ids,
        &BTreeMap::new(),
        &BTreeSet::new(),
    )?;
    let part = CorePart {
        id: PartId::new(*next_part),
        key,
        label,
        root,
    };
    *next_part += 1;
    Ok(part)
}

fn parse_feature_decl(
    items: &[SteelVal],
    next_part: &mut u64,
    next_node: &mut u64,
    param_ids: &BTreeMap<String, ParamId>,
) -> CoreResult<(CorePart, CoreFeatureDecl)> {
    if items.len() < 5 {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            "Each `(feature ...)` needs an id, `:role`, and expression body.",
        ));
    }

    let key = value_symbol_or_text(&items[1], "feature id")?;
    let mut role = None;
    let mut param_keys = Vec::new();
    let mut body = None;
    let mut index = 2usize;

    while index < items.len() {
        let keyword = symbol_name(&items[index])
            .ok()
            .map(|name| normalize_keyword(&name));
        match keyword.as_deref() {
            Some(":role") => {
                role = Some(value_symbol_or_text(
                    items.get(index + 1).ok_or_else(|| {
                        CompilerError::new(
                            CompilerErrorKind::Parse,
                            "`feature :role` missing value.",
                        )
                    })?,
                    "feature role",
                )?);
                index += 2;
            }
            Some(":params") => {
                let values = list_items(
                    items.get(index + 1).ok_or_else(|| {
                        CompilerError::new(
                            CompilerErrorKind::Parse,
                            "`feature :params` missing value list.",
                        )
                    })?,
                    "feature params",
                )?;
                param_keys = values
                    .iter()
                    .map(|value| value_symbol_or_text(value, "feature param key"))
                    .collect::<CoreResult<Vec<_>>>()?;
                index += 2;
            }
            _ => {
                if index != items.len() - 1 {
                    return Err(CompilerError::new(
                        CompilerErrorKind::Parse,
                        "Feature clause expects a single trailing body expression.",
                    ));
                }
                body = Some(&items[index]);
                index += 1;
            }
        }
    }

    let role = role.ok_or_else(|| {
        CompilerError::new(
            CompilerErrorKind::Parse,
            "Feature clause requires `:role` metadata.",
        )
    })?;
    let body = body.ok_or_else(|| {
        CompilerError::new(
            CompilerErrorKind::Parse,
            "Feature clause requires a body expression.",
        )
    })?;
    let root = parse_node(
        body,
        next_node,
        param_ids,
        &BTreeMap::new(),
        &BTreeSet::new(),
    )?;
    let part = CorePart {
        id: PartId::new(*next_part),
        key: key.clone(),
        label: humanize(&key),
        root,
    };
    *next_part += 1;
    Ok((
        part,
        CoreFeatureDecl {
            feature_id: key,
            role,
            param_keys,
        },
    ))
}

fn parse_analysis_decl(
    items: &[SteelVal],
    next_analysis: &mut u64,
    next_clause: &mut u64,
) -> CoreResult<CoreAnalysisDecl> {
    if items.len() < 2 {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            "Each `(analysis ...)` needs a name and at least one clause.",
        ));
    }

    let name = value_symbol_or_text(&items[1], "analysis id")?;
    let mut clauses = Vec::new();
    let mut part = String::new();
    let mut element = String::new();

    for item in items.iter().skip(2) {
        let clause = parse_analysis_clause(item, next_clause)?;
        match &clause.kind {
            CoreAnalysisClauseKind::LinearStatic { part: clause_part } if part.is_empty() => {
                part = clause_part.clone();
            }
            CoreAnalysisClauseKind::VolumeMesh {
                element: clause_element,
                ..
            } if element.is_empty() => {
                element = clause_element.clone();
            }
            _ => {}
        }
        clauses.push(clause);
    }

    let analysis = CoreAnalysisDecl {
        id: AnalysisId::new(*next_analysis),
        name,
        kind: CoreAnalysisKind::LinearStatic,
        part,
        element,
        clauses,
        span: None,
    };
    *next_analysis += 1;
    Ok(analysis)
}

fn parse_analysis_clause(
    value: &SteelVal,
    next_clause: &mut u64,
) -> CoreResult<CoreAnalysisClause> {
    let items = list_items(value, "analysis clause")?;
    let head =
        symbol_name(items.first().ok_or_else(|| {
            CompilerError::new(CompilerErrorKind::Parse, "Empty analysis clause.")
        })?)?;
    validate_analysis_clause_name(&head)?;
    let kind = match head.as_str() {
        "linear-static" => CoreAnalysisClauseKind::LinearStatic {
            part: parse_analysis_keyword_value(&items, ":part", "analysis part")?,
        },
        "question" => CoreAnalysisClauseKind::Question {
            question_id: value_symbol_or_text(
                items.get(1).ok_or_else(|| {
                    CompilerError::new(
                        CompilerErrorKind::Parse,
                        "`question` expects a question id.",
                    )
                })?,
                "analysis question id",
            )?,
            statement: parse_named_analysis_keyword_value(
                &items,
                ":statement",
                "analysis question statement",
            )?,
            decision: parse_named_analysis_keyword_value(
                &items,
                ":decision",
                "analysis question decision",
            )?,
            acceptance_metric_ids: parse_named_analysis_keyword_list(
                &items,
                ":acceptance-metrics",
                "analysis acceptance metrics",
            )?,
        },
        "acceptance-criterion" => CoreAnalysisClauseKind::AcceptanceCriterion {
            metric_id: parse_analysis_item_id(&items, "acceptance criterion")?,
            field: parse_named_analysis_keyword_value(&items, ":field", "acceptance field")?,
            comparison: parse_named_analysis_keyword_value(
                &items,
                ":comparison",
                "acceptance comparison",
            )?,
            limit: parse_named_analysis_keyword_value(&items, ":limit", "acceptance limit")?,
            unit: parse_named_analysis_keyword_value(&items, ":unit", "acceptance unit")?,
            requires_convergence: parse_named_analysis_keyword_bool(
                &items,
                ":requires-convergence",
                "acceptance convergence requirement",
            )?,
        },
        "idealization" => CoreAnalysisClauseKind::Idealization {
            kind: parse_analysis_item_id(&items, "idealization")?,
            justification: parse_named_analysis_keyword_value(
                &items,
                ":justification",
                "idealization justification",
            )?,
            accepted_by_user: parse_named_analysis_keyword_bool(
                &items,
                ":accepted",
                "idealization acceptance",
            )?,
        },
        "evidence" => CoreAnalysisClauseKind::Evidence {
            evidence_id: parse_analysis_item_id(&items, "evidence")?,
            subject: parse_named_analysis_keyword_value(&items, ":subject", "evidence subject")?,
            source: parse_named_analysis_keyword_value(&items, ":source", "evidence source")?,
            authority: parse_named_analysis_keyword_value(
                &items,
                ":authority",
                "evidence authority",
            )?,
            uncertainty_percent: parse_named_analysis_keyword_number(
                &items,
                ":uncertainty-percent",
                "evidence uncertainty percent",
            )?,
            decision_critical: parse_named_analysis_keyword_bool(
                &items,
                ":decision-critical",
                "decision-critical evidence flag",
            )?,
        },
        "input-evidence" => CoreAnalysisClauseKind::InputEvidence {
            input_name: parse_analysis_item_id(&items, "input evidence")?,
            evidence_id: parse_named_analysis_keyword_value(
                &items,
                ":evidence",
                "input evidence reference",
            )?,
        },
        "assumption" => CoreAnalysisClauseKind::Assumption {
            assumption_id: parse_analysis_item_id(&items, "assumption")?,
            category: parse_named_analysis_keyword_value(
                &items,
                ":category",
                "assumption category",
            )?,
            statement: parse_named_analysis_keyword_value(
                &items,
                ":statement",
                "assumption statement",
            )?,
            status: parse_named_analysis_keyword_value(&items, ":status", "assumption status")?,
            evidence_ids: parse_named_analysis_keyword_list(
                &items,
                ":evidence",
                "assumption evidence",
            )?,
        },
        "validation-evidence" => CoreAnalysisClauseKind::ValidationEvidence {
            validation_id: parse_analysis_item_id(&items, "validation evidence")?,
            kind: parse_named_analysis_keyword_value(&items, ":kind", "validation evidence kind")?,
            source: parse_named_analysis_keyword_value(
                &items,
                ":source",
                "validation evidence source",
            )?,
            result_digest: parse_named_analysis_keyword_value(
                &items,
                ":result-digest",
                "validation result digest",
            )?,
        },
        "material" => CoreAnalysisClauseKind::Material {
            name: value_symbol_or_text(
                items.get(1).ok_or_else(|| {
                    CompilerError::new(
                        CompilerErrorKind::Parse,
                        "`material` expects a material name.",
                    )
                })?,
                "analysis material name",
            )?,
            young_modulus: parse_fem_scalar_keyword(
                &items,
                ":young-modulus",
                "material Young's modulus",
            )?,
            poisson_ratio: parse_fem_scalar_keyword(
                &items,
                ":poisson-ratio",
                "material Poisson ratio",
            )?,
            density: parse_fem_scalar_keyword(&items, ":density", "material density")?,
            yield_strength: parse_fem_scalar_keyword(
                &items,
                ":yield-strength",
                "material yield strength",
            )?,
        },
        "volume-mesh" => CoreAnalysisClauseKind::VolumeMesh {
            element: parse_analysis_keyword_value(&items, ":element", "analysis element")?,
            size: parse_fem_scalar_keyword(&items, ":size", "volume mesh size")?,
            local_refinements: items
                .iter()
                .filter(|item| {
                    list_items(item, "local refinement")
                        .ok()
                        .and_then(|values| values.first().cloned())
                        .and_then(|head| symbol_name(&head).ok())
                        .as_deref()
                        == Some("refine")
                })
                .map(parse_local_refinement)
                .collect::<CoreResult<Vec<_>>>()?,
        },
        "refine" => {
            let refinement = parse_local_refinement(value)?;
            CoreAnalysisClauseKind::Refine {
                face_tag: refinement.face_tag,
                size: refinement.size,
            }
        }
        "topology-controls" => CoreAnalysisClauseKind::TopologyControls {
            volume_fraction: parse_fem_scalar_keyword(
                &items,
                ":volume-fraction",
                "topology volume fraction",
            )?,
            penalty: parse_fem_scalar_keyword(&items, ":penalty", "topology penalty")?,
            minimum_density: parse_fem_scalar_keyword(
                &items,
                ":minimum-density",
                "topology minimum density",
            )?,
            filter_radius: parse_fem_scalar_keyword(
                &items,
                ":filter-radius",
                "topology filter radius",
            )?,
            move_limit: parse_fem_scalar_keyword(&items, ":move-limit", "topology move limit")?,
            convergence_tolerance: parse_fem_scalar_keyword(
                &items,
                ":convergence-tolerance",
                "topology convergence tolerance",
            )?,
        },
        "passive-solid" => CoreAnalysisClauseKind::PassiveSolid {
            face_tag: parse_face_tag_keyword(&items)?,
            depth: parse_fem_scalar_keyword(&items, ":depth", "passive-solid depth")?,
        },
        "passive-void" => CoreAnalysisClauseKind::PassiveVoid {
            face_tag: parse_face_tag_keyword(&items)?,
            depth: parse_fem_scalar_keyword(&items, ":depth", "passive-void depth")?,
        },
        "fixed" => CoreAnalysisClauseKind::Fixed {
            face_tag: parse_face_tag_keyword(&items)?,
        },
        "prescribed-displacement" => CoreAnalysisClauseKind::PrescribedDisplacement {
            face_tag: parse_face_tag_keyword(&items)?,
            displacement: parse_optional_fem_vector_keyword(
                &items,
                ":displacement",
                "prescribed displacement",
            )?,
        },
        "surface-force" => CoreAnalysisClauseKind::SurfaceForce {
            face_tag: parse_face_tag_keyword(&items)?,
            total: parse_fem_vector_keyword(&items, ":total", "surface force total")?,
        },
        "traction" => CoreAnalysisClauseKind::Traction {
            face_tag: parse_face_tag_keyword(&items)?,
            vector: parse_fem_vector_keyword(&items, ":vector", "traction vector")?,
        },
        "pressure" => CoreAnalysisClauseKind::Pressure {
            face_tag: parse_face_tag_keyword(&items)?,
            pressure: parse_fem_scalar_keyword(&items, ":value", "pressure")?,
        },
        "solve" => CoreAnalysisClauseKind::Solve {
            method: parse_analysis_keyword_value(&items, ":method", "analysis method")?,
        },
        other => {
            return Err(CompilerError::new(
                CompilerErrorKind::UnsupportedFeature,
                format!("Unsupported analysis clause `{}`.", other),
            ))
        }
    };

    let clause = CoreAnalysisClause {
        id: AnalysisClauseId::new(*next_clause),
        kind,
        span: None,
    };
    *next_clause += 1;
    Ok(clause)
}

const ANALYSIS_CLAUSE_NAMES: &[&str] = &[
    "linear-static",
    "question",
    "acceptance-criterion",
    "idealization",
    "evidence",
    "input-evidence",
    "assumption",
    "validation-evidence",
    "material",
    "volume-mesh",
    "refine",
    "topology-controls",
    "passive-solid",
    "passive-void",
    "fixed",
    "prescribed-displacement",
    "surface-force",
    "traction",
    "pressure",
    "solve",
];

fn validate_analysis_clause_name(head: &str) -> CoreResult<()> {
    if ANALYSIS_CLAUSE_NAMES.contains(&head) {
        Ok(())
    } else {
        Err(CompilerError::new(
            CompilerErrorKind::UnsupportedFeature,
            format!(
                "Unsupported analysis clause `{head}`. Supported clauses: {}.",
                ANALYSIS_CLAUSE_NAMES.join(", ")
            ),
        ))
    }
}

fn parse_analysis_keyword_value(
    items: &[SteelVal],
    keyword: &str,
    label: &str,
) -> CoreResult<String> {
    let mut index = 1usize;
    while index + 1 < items.len() {
        let name = symbol_name(&items[index])
            .ok()
            .map(|name| normalize_keyword(&name))
            .unwrap_or_default();
        if name == keyword {
            return value_symbol_or_text(&items[index + 1], label);
        }
        index += 2;
    }
    Ok(String::new())
}

fn parse_fem_scalar(value: &SteelVal, label: &str) -> CoreResult<CoreAnalysisScalarExpr> {
    match value {
        SteelVal::IntV(value) => Ok(CoreAnalysisScalarExpr::Literal {
            value: *value as f64,
            unit: String::new(),
        }),
        SteelVal::NumV(value) => Ok(CoreAnalysisScalarExpr::Literal {
            value: *value,
            unit: String::new(),
        }),
        SteelVal::SymbolV(symbol) => {
            let token = symbol.to_string();
            if let Some((value, unit)) = parse_fem_scalar_token(&token) {
                Ok(CoreAnalysisScalarExpr::Literal { value, unit })
            } else {
                Ok(CoreAnalysisScalarExpr::Parameter {
                    key: token,
                    scale: 1.0,
                })
            }
        }
        SteelVal::ListV(_) => {
            let values = list_items(value, label)?;
            if values.len() == 2 && symbol_name(&values[0]).ok().as_deref() == Some("-") {
                return match parse_fem_scalar(&values[1], label)? {
                    CoreAnalysisScalarExpr::Literal { value, unit } => {
                        Ok(CoreAnalysisScalarExpr::Literal {
                            value: -value,
                            unit,
                        })
                    }
                    CoreAnalysisScalarExpr::Parameter { key, scale } => {
                        Ok(CoreAnalysisScalarExpr::Parameter { key, scale: -scale })
                    }
                };
            }
            Err(CompilerError::new(
                CompilerErrorKind::UnsupportedFeature,
                format!("{label} supports a literal, parameter, or unary negated parameter."),
            ))
        }
        other => Err(CompilerError::new(
            CompilerErrorKind::TypeMismatch,
            format!("{label} expected a FEM scalar, received {other:?}"),
        )),
    }
}

fn find_fem_keyword<'a>(
    items: &'a [SteelVal],
    keyword: &str,
    label: &str,
) -> CoreResult<&'a SteelVal> {
    items
        .windows(2)
        .find(|pair| {
            symbol_name(&pair[0])
                .ok()
                .is_some_and(|name| normalize_keyword(&name) == keyword)
        })
        .map(|pair| &pair[1])
        .ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Parse,
                format!("Missing required {label}."),
            )
        })
}

fn parse_fem_scalar_keyword(
    items: &[SteelVal],
    keyword: &str,
    label: &str,
) -> CoreResult<CoreAnalysisScalarExpr> {
    parse_fem_scalar(find_fem_keyword(items, keyword, label)?, label)
}

fn parse_face_tag_keyword(items: &[SteelVal]) -> CoreResult<String> {
    let selector = find_fem_keyword(items, ":faces", "FEM face selector")?;
    let selector_items = list_items(selector, "FEM face selector")?;
    if selector_items.len() != 2 || symbol_name(&selector_items[0]).ok().as_deref() != Some("tag") {
        return Err(CompilerError::new(
            CompilerErrorKind::UnsupportedFeature,
            "FEM face selector must be `(tag name)`.",
        ));
    }
    value_symbol_or_text(&selector_items[1], "FEM face tag")
}

fn parse_fem_vector_keyword(
    items: &[SteelVal],
    keyword: &str,
    label: &str,
) -> CoreResult<[CoreAnalysisScalarExpr; 3]> {
    let values = list_items(find_fem_keyword(items, keyword, label)?, label)?;
    if values.len() != 3 {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            format!("{label} must contain exactly three components."),
        ));
    }
    Ok([
        parse_fem_scalar(&values[0], label)?,
        parse_fem_scalar(&values[1], label)?,
        parse_fem_scalar(&values[2], label)?,
    ])
}

fn parse_optional_fem_vector_keyword(
    items: &[SteelVal],
    keyword: &str,
    label: &str,
) -> CoreResult<[Option<CoreAnalysisScalarExpr>; 3]> {
    let values = list_items(find_fem_keyword(items, keyword, label)?, label)?;
    if values.len() != 3 {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            format!("{label} must contain exactly three components."),
        ));
    }
    let parse_component = |value: &SteelVal| -> CoreResult<Option<CoreAnalysisScalarExpr>> {
        if symbol_name(value)
            .ok()
            .is_some_and(|name| matches!(name.as_str(), "free" | "_"))
        {
            Ok(None)
        } else {
            parse_fem_scalar(value, label).map(Some)
        }
    };
    Ok([
        parse_component(&values[0])?,
        parse_component(&values[1])?,
        parse_component(&values[2])?,
    ])
}

fn parse_local_refinement(value: &SteelVal) -> CoreResult<CoreAnalysisLocalRefinement> {
    let items = list_items(value, "local FEM refinement")?;
    Ok(CoreAnalysisLocalRefinement {
        face_tag: parse_face_tag_keyword(&items)?,
        size: parse_fem_scalar_keyword(&items, ":size", "local refinement size")?,
    })
}

fn parse_named_analysis_keyword_value(
    items: &[SteelVal],
    keyword: &str,
    label: &str,
) -> CoreResult<String> {
    let mut index = 2usize;
    while index + 1 < items.len() {
        let name = symbol_name(&items[index])
            .ok()
            .map(|name| normalize_keyword(&name))
            .unwrap_or_default();
        if name == keyword {
            let value = value_symbol_or_text(&items[index + 1], label)?;
            if value.trim().is_empty() {
                return Err(CompilerError::new(
                    CompilerErrorKind::Parse,
                    format!("{label} must not be empty."),
                ));
            }
            return Ok(value);
        }
        index += 2;
    }
    Err(CompilerError::new(
        CompilerErrorKind::Parse,
        format!("Missing required {label}."),
    ))
}

fn parse_named_analysis_keyword_list(
    items: &[SteelVal],
    keyword: &str,
    label: &str,
) -> CoreResult<Vec<String>> {
    let mut index = 2usize;
    while index + 1 < items.len() {
        let name = symbol_name(&items[index])
            .ok()
            .map(|name| normalize_keyword(&name))
            .unwrap_or_default();
        if name == keyword {
            let values = list_items(&items[index + 1], label)?
                .iter()
                .map(|value| value_symbol_or_text(value, label))
                .collect::<CoreResult<Vec<_>>>()?;
            if values.is_empty() {
                return Err(CompilerError::new(
                    CompilerErrorKind::Parse,
                    format!("{label} must not be empty."),
                ));
            }
            return Ok(values);
        }
        index += 2;
    }
    Err(CompilerError::new(
        CompilerErrorKind::Parse,
        format!("Missing required {label}."),
    ))
}

fn parse_analysis_item_id(items: &[SteelVal], label: &str) -> CoreResult<String> {
    value_symbol_or_text(
        items.get(1).ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Parse,
                format!("`{label}` expects an id."),
            )
        })?,
        &format!("{label} id"),
    )
}

fn parse_named_analysis_keyword_number(
    items: &[SteelVal],
    keyword: &str,
    label: &str,
) -> CoreResult<f64> {
    let value = find_analysis_keyword(items, keyword, label)?;
    number_value(value, label)
}

fn parse_named_analysis_keyword_bool(
    items: &[SteelVal],
    keyword: &str,
    label: &str,
) -> CoreResult<bool> {
    let value = find_analysis_keyword(items, keyword, label)?;
    bool_value(value, label)
}

fn find_analysis_keyword<'a>(
    items: &'a [SteelVal],
    keyword: &str,
    label: &str,
) -> CoreResult<&'a SteelVal> {
    let mut index = 2usize;
    while index + 1 < items.len() {
        if symbol_name(&items[index])
            .ok()
            .is_some_and(|name| normalize_keyword(&name) == keyword)
        {
            return Ok(&items[index + 1]);
        }
        index += 2;
    }
    Err(CompilerError::new(
        CompilerErrorKind::Parse,
        format!("Missing required {label}."),
    ))
}

fn parse_node(
    value: &SteelVal,
    next_node: &mut u64,
    param_ids: &BTreeMap<String, ParamId>,
    node_refs: &BTreeMap<String, NodeId>,
    local_names: &BTreeSet<String>,
) -> CoreResult<CoreNode> {
    let id = {
        let current = *next_node;
        *next_node += 1;
        NodeId::new(current)
    };

    let (kind, value_kind) = match value {
        SteelVal::BoolV(flag) => (
            CoreNodeKind::Literal(CoreLiteral::Boolean(*flag)),
            CoreValueKind::Boolean,
        ),
        SteelVal::IntV(_) | SteelVal::NumV(_) => (
            CoreNodeKind::Literal(CoreLiteral::Number(number_value(value, "number literal")?)),
            CoreValueKind::Number,
        ),
        SteelVal::StringV(text) => (
            CoreNodeKind::Literal(CoreLiteral::Text(text.to_string())),
            CoreValueKind::Text,
        ),
        SteelVal::SymbolV(symbol) => {
            let symbol = symbol.to_string();
            if let Some((number, _)) = parse_numeric_text_with_optional_unit(&symbol) {
                (
                    CoreNodeKind::Literal(CoreLiteral::Number(number)),
                    CoreValueKind::Number,
                )
            } else {
                match symbol.as_str() {
                    "start" => (
                        CoreNodeKind::Literal(CoreLiteral::Symbol(CoreSymbol::Start)),
                        CoreValueKind::Any,
                    ),
                    "end" => (
                        CoreNodeKind::Literal(CoreLiteral::Symbol(CoreSymbol::End)),
                        CoreValueKind::Any,
                    ),
                    "xy" => (
                        CoreNodeKind::Literal(CoreLiteral::Symbol(CoreSymbol::Xy)),
                        CoreValueKind::Any,
                    ),
                    "yz" => (
                        CoreNodeKind::Literal(CoreLiteral::Symbol(CoreSymbol::Yz)),
                        CoreValueKind::Any,
                    ),
                    "xz" => (
                        CoreNodeKind::Literal(CoreLiteral::Symbol(CoreSymbol::Xz)),
                        CoreValueKind::Any,
                    ),
                    name if local_names.contains(name) => (
                        CoreNodeKind::Reference(CoreReference::Local(name.to_string())),
                        CoreValueKind::Any,
                    ),
                    name if node_refs.contains_key(name) => (
                        CoreNodeKind::Reference(CoreReference::Node(*node_refs.get(name).unwrap())),
                        CoreValueKind::Any,
                    ),
                    name if param_ids.contains_key(name) => (
                        CoreNodeKind::Reference(CoreReference::Parameter(
                            *param_ids.get(name).unwrap(),
                        )),
                        CoreValueKind::Any,
                    ),
                    name => (
                        CoreNodeKind::Reference(CoreReference::Local(name.to_string())),
                        CoreValueKind::Any,
                    ),
                }
            }
        }
        SteelVal::ListV(_) | SteelVal::VectorV(_) => {
            let items = list_items(value, "node expression")?;
            if is_point_literal(&items) {
                match items.len() {
                    2 => (
                        CoreNodeKind::Literal(CoreLiteral::Point2([
                            number_value(&items[0], "point x")?,
                            number_value(&items[1], "point y")?,
                        ])),
                        CoreValueKind::Point2,
                    ),
                    3 => (
                        CoreNodeKind::Literal(CoreLiteral::Point3([
                            number_value(&items[0], "point x")?,
                            number_value(&items[1], "point y")?,
                            number_value(&items[2], "point z")?,
                        ])),
                        CoreValueKind::Point3,
                    ),
                    _ => unreachable!(),
                }
            } else if let Some(head) = items.first() {
                if let Ok(op_name) = symbol_name(head)
                    .ok()
                    .filter(|_| steel_numeric_literal(head).is_none())
                    .ok_or(())
                {
                    if normalize_keyword(&op_name).starts_with(':') {
                        (
                            CoreNodeKind::List(
                                items
                                    .iter()
                                    .map(|item| {
                                        parse_node(
                                            item,
                                            next_node,
                                            param_ids,
                                            node_refs,
                                            local_names,
                                        )
                                    })
                                    .collect::<CoreResult<Vec<_>>>()?,
                            ),
                            CoreValueKind::List,
                        )
                    } else if op_name == "build" {
                        let build = parse_build_node(&items, next_node, param_ids, local_names)?;
                        (build, CoreValueKind::Solid)
                    } else if op_name == "hole" {
                        parse_typed_hole_call(&items[1..], next_node)?
                    } else if op_name == "analysis" {
                        return Err(CompilerError::new(
                            CompilerErrorKind::TypeMismatch,
                            "analysis declarations are top-level metadata and cannot be used as geometry.",
                        ));
                    } else if matches!(op_name.as_str(), "fem-max" | "fem-min") {
                        return Err(CompilerError::new(
                            CompilerErrorKind::TypeMismatch,
                            "FEM results cannot drive same-version geometry: analysis-to-geometry cycle. Run parameter edit -> geometry preview -> FEM -> metric inspection as an outer sequence.",
                        ));
                    } else if op_name == "verify" {
                        return Err(CompilerError::new(
                            CompilerErrorKind::UnsupportedFeature,
                            "`verify` is top-level only in this slice.",
                        ));
                    } else if op_name == "if" && items.len() == 4 {
                        (
                            CoreNodeKind::If {
                                condition: Box::new(parse_node(
                                    &items[1],
                                    next_node,
                                    param_ids,
                                    node_refs,
                                    local_names,
                                )?),
                                then_branch: Box::new(parse_node(
                                    &items[2],
                                    next_node,
                                    param_ids,
                                    node_refs,
                                    local_names,
                                )?),
                                else_branch: Box::new(parse_node(
                                    &items[3],
                                    next_node,
                                    param_ids,
                                    node_refs,
                                    local_names,
                                )?),
                            },
                            CoreValueKind::Any,
                        )
                    } else {
                        let mut args = Vec::new();
                        let mut keywords = Vec::new();
                        let mut index = 1usize;
                        let mut body_locals = local_names.clone();
                        if matches!(
                            op_name.as_str(),
                            "repeat" | "repeat-union" | "repeat-compound" | "repeat-pick"
                        ) {
                            if let Some(index_symbol) = items.get(1).and_then(|node| match node {
                                SteelVal::SymbolV(symbol) => Some(symbol.to_string()),
                                _ => None,
                            }) {
                                body_locals.insert(index_symbol);
                            }
                        }
                        while index < items.len() {
                            if let Ok(name) = symbol_name(&items[index]) {
                                let normalized = normalize_keyword(&name);
                                if normalized.starts_with(':') && index + 1 < items.len() {
                                    let value = parse_node(
                                        &items[index + 1],
                                        next_node,
                                        param_ids,
                                        node_refs,
                                        &body_locals,
                                    )?;
                                    let keyword_name =
                                        normalized.trim_start_matches(':').to_string();
                                    keywords.push(
                                        match selector_payload_for_keyword(&keyword_name, &value)? {
                                            Some(selector) => CoreKeywordArg::selector(
                                                keyword_name.clone(),
                                                value.clone(),
                                                selector,
                                            ),
                                            None => {
                                                CoreKeywordArg::expr(keyword_name.clone(), value)
                                            }
                                        },
                                    );
                                    index += 2;
                                    continue;
                                }
                            }
                            args.push(parse_node(
                                &items[index],
                                next_node,
                                param_ids,
                                node_refs,
                                &body_locals,
                            )?);
                            index += 1;
                        }
                        if op_name == "ring" {
                            parse_ring_alias_call(args, keywords, next_node)?
                        } else {
                            let value_kind = infer_call_value_kind(&op_name, &args);
                            (
                                CoreNodeKind::Call {
                                    op: map_operation(&op_name),
                                    args,
                                    keywords,
                                },
                                value_kind,
                            )
                        }
                    }
                } else {
                    (
                        CoreNodeKind::List(
                            items
                                .iter()
                                .map(|item| {
                                    parse_node(item, next_node, param_ids, node_refs, local_names)
                                })
                                .collect::<CoreResult<Vec<_>>>()?,
                        ),
                        CoreValueKind::List,
                    )
                }
            } else {
                (CoreNodeKind::List(Vec::new()), CoreValueKind::List)
            }
        }
        other => {
            return Err(CompilerError::new(
                CompilerErrorKind::UnsupportedFeature,
                format!("Unsupported Steel value in CAD compiler: {:?}", other),
            ))
        }
    };

    Ok(CoreNode::new(id, kind, value_kind))
}

fn parse_typed_hole_call(
    args: &[SteelVal],
    next_node: &mut u64,
) -> CoreResult<(CoreNodeKind, CoreValueKind)> {
    let mut type_name = None;
    let mut goal = None;
    let mut index = 0usize;

    while index < args.len() {
        let key = normalize_keyword(&symbol_name(&args[index])?);
        let value = args.get(index + 1).ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::Parse,
                format!("Typed hole option `{}` missing value.", key),
            )
        })?;
        match key.as_str() {
            ":type" => type_name = Some(value_symbol_or_text(value, "hole type")?),
            ":goal" => goal = Some(value_symbol_or_text(value, "hole goal")?),
            other => {
                return Err(CompilerError::new(
                    CompilerErrorKind::UnsupportedFeature,
                    format!("Unsupported typed hole option `{}`.", other),
                ))
            }
        }
        index += 2;
    }

    typed_hole_call(type_name, goal, next_node)
}

fn parse_ring_alias_call(
    args: Vec<CoreNode>,
    keywords: Vec<CoreKeywordArg>,
    next_node: &mut u64,
) -> CoreResult<(CoreNodeKind, CoreValueKind)> {
    if !keywords.is_empty() {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            "`ring` does not accept keyword arguments.",
        ));
    }
    if args.len() != 2 {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            "`ring` expects outer-radius and inner-radius.",
        ));
    }

    let outer_args = vec![args[0].clone()];
    let inner_args = vec![args[1].clone()];

    let outer = CoreNode::new(
        alloc_node_id(next_node),
        CoreNodeKind::Call {
            op: CoreOperation::Primitive(CorePrimitive::Circle),
            args: outer_args,
            keywords: Vec::new(),
        },
        CoreValueKind::Sketch,
    );
    let inner = CoreNode::new(
        alloc_node_id(next_node),
        CoreNodeKind::Call {
            op: CoreOperation::Primitive(CorePrimitive::Circle),
            args: inner_args,
            keywords: Vec::new(),
        },
        CoreValueKind::Sketch,
    );

    Ok((
        CoreNodeKind::Call {
            op: CoreOperation::Primitive(CorePrimitive::Profile),
            args: Vec::new(),
            keywords: vec![
                CoreKeywordArg::expr("outer".to_string(), outer),
                CoreKeywordArg::expr("holes".to_string(), inner),
            ],
        },
        CoreValueKind::Sketch,
    ))
}

fn typed_hole_call(
    type_name: Option<String>,
    goal: Option<String>,
    next_node: &mut u64,
) -> CoreResult<(CoreNodeKind, CoreValueKind)> {
    let type_name = type_name.ok_or_else(|| {
        CompilerError::new(CompilerErrorKind::Parse, "Typed hole requires `:type`.")
    })?;
    let value_kind = typed_hole_value_kind(&type_name)?;
    let mut keywords = vec![CoreKeywordArg::expr(
        "type".to_string(),
        CoreNode::new(
            alloc_node_id(next_node),
            CoreNodeKind::Literal(CoreLiteral::Text(type_name)),
            CoreValueKind::Text,
        ),
    )];
    if let Some(goal) = goal {
        keywords.push(CoreKeywordArg::expr(
            "goal".to_string(),
            CoreNode::new(
                alloc_node_id(next_node),
                CoreNodeKind::Literal(CoreLiteral::Text(goal)),
                CoreValueKind::Text,
            ),
        ));
    }
    Ok((
        CoreNodeKind::Call {
            op: CoreOperation::Custom("hole".to_string()),
            args: vec![],
            keywords,
        },
        value_kind,
    ))
}

fn typed_hole_value_kind(type_name: &str) -> CoreResult<CoreValueKind> {
    match type_name.to_ascii_lowercase().as_str() {
        "solid" => Ok(CoreValueKind::Solid),
        "sketch" => Ok(CoreValueKind::Sketch),
        "path" => Ok(CoreValueKind::Path),
        "shape" => Ok(CoreValueKind::Solid),
        other => Err(CompilerError::new(
            CompilerErrorKind::TypeMismatch,
            format!(
                "Typed hole `:type` expected solid, sketch, path, or shape; got `{}`.",
                other
            ),
        )),
    }
}

fn parse_build_node(
    items: &[SteelVal],
    next_node: &mut u64,
    param_ids: &BTreeMap<String, ParamId>,
    local_names: &BTreeSet<String>,
) -> CoreResult<CoreNodeKind> {
    if items.len() < 2 {
        return Err(CompilerError::new(
            CompilerErrorKind::Parse,
            "`build` expects shape bindings and a result.",
        ));
    }
    let mut bindings = Vec::new();
    let mut seen = BTreeMap::new();
    let mut result = None;
    for form in items.iter().skip(1) {
        let stmt = list_items(form, "build statement")?;
        let head = symbol_name(stmt.first().ok_or_else(|| {
            CompilerError::new(CompilerErrorKind::Parse, "Empty build statement.")
        })?)?;
        match head.as_str() {
            "shape" => {
                if result.is_some() {
                    return Err(CompilerError::new(
                        CompilerErrorKind::Parse,
                        "`build` cannot define shapes after `(result ...)`.",
                    ));
                }
                if stmt.len() != 3 {
                    return Err(CompilerError::new(
                        CompilerErrorKind::Parse,
                        "`shape` expects a name and expression.",
                    ));
                }
                let name = value_symbol_or_text(&stmt[1], "shape name")?;
                if seen.contains_key(&name) {
                    return Err(CompilerError::new(
                        CompilerErrorKind::Parse,
                        format!("`build` cannot rebind shape `{}`.", name),
                    ));
                }
                let value = parse_node(&stmt[2], next_node, param_ids, &seen, local_names)?;
                seen.insert(name.clone(), value.id);
                bindings.push(CoreShapeBinding { name, value });
            }
            "result" => {
                if result.is_some() {
                    return Err(CompilerError::new(
                        CompilerErrorKind::Parse,
                        "`build` requires exactly one `(result ...)` clause.",
                    ));
                }
                if stmt.len() != 2 {
                    return Err(CompilerError::new(
                        CompilerErrorKind::Parse,
                        "`result` expects exactly one expression.",
                    ));
                }
                result = Some(Box::new(parse_node(
                    &stmt[1],
                    next_node,
                    param_ids,
                    &seen,
                    local_names,
                )?));
            }
            other => {
                return Err(CompilerError::new(
                    CompilerErrorKind::UnsupportedFeature,
                    format!("Unsupported `build` clause `{}`.", other),
                ))
            }
        }
    }
    let result = result.ok_or_else(|| {
        CompilerError::new(
            CompilerErrorKind::Parse,
            "`build` requires exactly one `(result ...)` clause.",
        )
    })?;
    Ok(CoreNodeKind::Build { bindings, result })
}

fn list_items(value: &SteelVal, context: &str) -> CoreResult<Vec<SteelVal>> {
    match value {
        SteelVal::ListV(list) => Ok(list.iter().cloned().collect()),
        SteelVal::VectorV(vector) => Ok(vector.iter().cloned().collect()),
        other => Err(CompilerError::new(
            CompilerErrorKind::TypeMismatch,
            format!("{} expected a list, received {:?}", context, other),
        )),
    }
}

fn symbol_name(value: &SteelVal) -> CoreResult<String> {
    match value {
        SteelVal::SymbolV(symbol) => Ok(symbol.to_string()),
        SteelVal::StringV(text) => Ok(text.to_string()),
        other => Err(CompilerError::new(
            CompilerErrorKind::TypeMismatch,
            format!("Expected symbol, received {:?}", other),
        )),
    }
}

fn value_symbol_or_text(value: &SteelVal, context: &str) -> CoreResult<String> {
    match value {
        SteelVal::SymbolV(symbol) => Ok(symbol.to_string()),
        SteelVal::StringV(text) => Ok(text.to_string()),
        other => Err(CompilerError::new(
            CompilerErrorKind::TypeMismatch,
            format!("{} expected symbol or text, received {:?}", context, other),
        )),
    }
}

fn number_value(value: &SteelVal, context: &str) -> CoreResult<f64> {
    steel_numeric_literal(value)
        .map(|(number, _)| number)
        .ok_or_else(|| {
            CompilerError::new(
                CompilerErrorKind::TypeMismatch,
                format!("{} expected a number, received {:?}", context, value),
            )
        })
}

fn steel_numeric_literal(value: &SteelVal) -> Option<(f64, Option<&'static str>)> {
    match value {
        SteelVal::IntV(n) => Some((*n as f64, None)),
        SteelVal::NumV(n) => Some((*n, None)),
        SteelVal::SymbolV(symbol) => parse_numeric_text_with_optional_unit(&symbol.to_string()),
        _ => None,
    }
}

fn bool_value(value: &SteelVal, context: &str) -> CoreResult<bool> {
    match value {
        SteelVal::BoolV(flag) => Ok(*flag),
        other => Err(CompilerError::new(
            CompilerErrorKind::TypeMismatch,
            format!("{} expected a boolean, received {:?}", context, other),
        )),
    }
}

fn is_point_literal(items: &[SteelVal]) -> bool {
    matches!(items.len(), 2 | 3)
        && items
            .iter()
            .all(|item| steel_numeric_literal(item).is_some())
}

fn map_operation(name: &str) -> CoreOperation {
    match name {
        "box" => CoreOperation::Primitive(CorePrimitive::Box),
        "sphere" => CoreOperation::Primitive(CorePrimitive::Sphere),
        "cylinder" => CoreOperation::Primitive(CorePrimitive::Cylinder),
        "cone" => CoreOperation::Primitive(CorePrimitive::Cone),
        "torus" => CoreOperation::Primitive(CorePrimitive::Torus),
        "wedge" => CoreOperation::Primitive(CorePrimitive::Wedge),
        "ellipse" => CoreOperation::Primitive(CorePrimitive::Ellipse),
        "slot-overall" | "slot_overall" => CoreOperation::Primitive(CorePrimitive::Slot),
        "slot-arc" | "slot_arc" => CoreOperation::Primitive(CorePrimitive::SlotArc),
        "circle" => CoreOperation::Primitive(CorePrimitive::Circle),
        "rectangle" => CoreOperation::Primitive(CorePrimitive::Rectangle),
        "rounded-rect" | "rounded_rect" => {
            CoreOperation::Primitive(CorePrimitive::RoundedRectangle)
        }
        "rounded-polygon" | "rounded_polygon" => {
            CoreOperation::Primitive(CorePrimitive::RoundedPolygon)
        }
        "polygon" => CoreOperation::Primitive(CorePrimitive::Polygon),
        "profile" => CoreOperation::Primitive(CorePrimitive::Profile),
        "make-face" => CoreOperation::Primitive(CorePrimitive::MakeFace),
        "text" => CoreOperation::Primitive(CorePrimitive::Text),
        "svg" => CoreOperation::Primitive(CorePrimitive::Svg),
        "import-stl" => CoreOperation::Primitive(CorePrimitive::Stl),
        "empty" => CoreOperation::Primitive(CorePrimitive::Empty),
        "union" | "fuse" => CoreOperation::Boolean(CoreBooleanOp::Union),
        "difference" | "cut" => CoreOperation::Boolean(CoreBooleanOp::Difference),
        "intersection" | "common" => CoreOperation::Boolean(CoreBooleanOp::Intersection),
        "xor" => CoreOperation::Boolean(CoreBooleanOp::Xor),
        "translate" => CoreOperation::Transform(CoreTransformOp::Translate),
        "rotate" => CoreOperation::Transform(CoreTransformOp::Rotate),
        "scale" => CoreOperation::Transform(CoreTransformOp::Scale),
        "mirror" => CoreOperation::Transform(CoreTransformOp::Mirror),
        "extrude" => CoreOperation::Surface(CoreSurfaceOp::Extrude),
        "revolve" => CoreOperation::Surface(CoreSurfaceOp::Revolve),
        "loft" => CoreOperation::Surface(CoreSurfaceOp::Loft),
        "sweep" => CoreOperation::Surface(CoreSurfaceOp::Sweep),
        "shell" => CoreOperation::Surface(CoreSurfaceOp::Shell),
        "offset" => CoreOperation::Surface(CoreSurfaceOp::Offset),
        "offset-rounded" | "offset_rounded" => CoreOperation::Surface(CoreSurfaceOp::OffsetRounded),
        "fillet" => CoreOperation::Surface(CoreSurfaceOp::Fillet),
        "chamfer" => CoreOperation::Surface(CoreSurfaceOp::Chamfer),
        "taper" => CoreOperation::Surface(CoreSurfaceOp::Taper),
        "twist" => CoreOperation::Surface(CoreSurfaceOp::Twist),
        "draft" => CoreOperation::Surface(CoreSurfaceOp::Draft),
        "polyline" | "path" => CoreOperation::Path(CorePathOp::Polyline),
        "bezier-path" => CoreOperation::Path(CorePathOp::BezierPath),
        "bspline" => CoreOperation::Path(CorePathOp::Bspline),
        "linear-array" => CoreOperation::Array(CoreArrayOp::LinearArray),
        "radial-array" => CoreOperation::Array(CoreArrayOp::RadialArray),
        "grid-array" => CoreOperation::Array(CoreArrayOp::GridArray),
        "arc-array" => CoreOperation::Array(CoreArrayOp::ArcArray),
        "repeat" => CoreOperation::Array(CoreArrayOp::Repeat),
        "repeat-union" => CoreOperation::Array(CoreArrayOp::RepeatUnion),
        "repeat-compound" => CoreOperation::Array(CoreArrayOp::RepeatCompound),
        "repeat-pick" => CoreOperation::Array(CoreArrayOp::RepeatPick),
        "plane" => CoreOperation::Frame(CoreFrameOp::Plane),
        "location" => CoreOperation::Frame(CoreFrameOp::Location),
        "path-frame" => CoreOperation::Frame(CoreFrameOp::PathFrame),
        "place" => CoreOperation::Frame(CoreFrameOp::Place),
        "clip-box" => CoreOperation::Frame(CoreFrameOp::ClipBox),
        "clip-plane" => CoreOperation::Frame(CoreFrameOp::ClipPlane),
        "compound" => CoreOperation::Meta(CoreMetaOp::Group),
        _ => CoreOperation::Custom(name.to_string()),
    }
}

fn infer_value_kind(name: &str) -> CoreValueKind {
    match name {
        "+" | "-" | "*" | "/" | "min" | "max" | "clamp" | "lerp" | "smoothstep" | "sin" | "cos"
        | "tan" | "atan" | "atan2" | "deg" | "rad" | "deg->rad" | "rad->deg" | "abs" | "sqrt"
        | "floor" | "signed-pow" | "hash01" | "hash-signed" | "noise2" | "fbm2" | "voronoi2"
        | "cell-distance2" => CoreValueKind::Number,
        "not" | "and" | "or" | "=" | ">" | ">=" | "<" | "<=" | "even?" | "odd?" | "zero?"
        | "null?" | "empty?" | "list?" => CoreValueKind::Boolean,
        "list"
        | "append"
        | "reverse"
        | "range"
        | "map"
        | "filter"
        | "zip"
        | "enumerate"
        | "linspace"
        | "flat-map"
        | "concat-map"
        | "flat_map"
        | "concat_map"
        | "jittered-grid"
        | "polar-points"
        | "organic-loop"
        | "wave-loop"
        | "voronoi-cells"
        | "lorenz-points"
        | "rossler-points"
        | "logistic-bifurcation-points"
        | "henon-points" => CoreValueKind::List,
        "jitter2" | "superellipse-point" => CoreValueKind::Point2,
        "mesh" => CoreValueKind::Mesh,
        "empty" => CoreValueKind::Any,
        "circle"
        | "ellipse"
        | "ring"
        | "rectangle"
        | "rounded-rect"
        | "rounded_rect"
        | "rounded-polygon"
        | "rounded_polygon"
        | "regular-polygon"
        | "regular_polygon"
        | "voronoi-cell"
        | "voronoi_cell"
        | "trapezoid"
        | "slot-overall"
        | "slot_overall"
        | "slot-center-to-center"
        | "slot_center_to_center"
        | "slot-center-point"
        | "slot_center_point"
        | "slot-arc"
        | "slot_arc"
        | "polygon"
        | "profile"
        | "import-profile"
        | "make-face"
        | "text"
        | "svg"
        | "offset"
        | "offset-rounded" => CoreValueKind::Sketch,
        "bezier-path" | "path" | "polyline" => CoreValueKind::Path,
        "bspline" => CoreValueKind::Sketch,
        "plane" | "location" | "path-frame" => CoreValueKind::Frame,
        "compound" | "repeat-compound" => CoreValueKind::Compound,
        _ => CoreValueKind::Solid,
    }
}

fn infer_call_value_kind(name: &str, args: &[CoreNode]) -> CoreValueKind {
    match name {
        "list-ref" => match (args.first(), args.get(1)) {
            (
                Some(CoreNode {
                    kind: CoreNodeKind::List(items),
                    ..
                }),
                Some(CoreNode {
                    kind: CoreNodeKind::Literal(CoreLiteral::Number(index)),
                    ..
                }),
            ) if *index >= 0.0 && index.fract() == 0.0 => items
                .get(*index as usize)
                .map(|item| item.value_kind)
                .unwrap_or(CoreValueKind::Any),
            _ => CoreValueKind::Any,
        },
        "assoc" => CoreValueKind::List,
        "place" => args
            .get(1)
            .map(|shape| shape.value_kind)
            .unwrap_or(CoreValueKind::Any),
        "union" | "fuse" | "difference" | "cut" | "intersection" | "common" | "xor" => {
            let mut saw_sketch = false;
            let mut saw_solid = false;
            for arg in args {
                match arg.value_kind {
                    CoreValueKind::Sketch => saw_sketch = true,
                    CoreValueKind::Solid | CoreValueKind::Compound | CoreValueKind::Mesh => {
                        saw_solid = true
                    }
                    _ => {}
                }
            }
            if saw_sketch && !saw_solid {
                CoreValueKind::Sketch
            } else {
                infer_value_kind(name)
            }
        }
        _ => infer_value_kind(name),
    }
}

fn is_apply_splice_operation(name: &str) -> bool {
    matches!(
        name,
        "union" | "fuse" | "difference" | "cut" | "intersection" | "common" | "compound" | "append"
    )
}

fn emit_program(program: &CoreProgram) -> String {
    let param_names = program
        .parameters
        .iter()
        .map(|param| (param.id.raw(), param.key.clone()))
        .collect::<BTreeMap<_, _>>();
    let mut out = String::from("(model");
    for (key, value) in &program.metadata {
        out.push_str("\n  (meta ");
        out.push_str(key);
        out.push(' ');
        out.push_str(&emit_metadata_value(value));
        out.push(')');
    }
    if !program.parameters.is_empty() || !program.constraints.relations.is_empty() {
        out.push_str("\n  (params");
        for param in &program.parameters {
            out.push_str("\n    ");
            out.push_str(&emit_param(param));
        }
        if !program.constraints.relations.is_empty() {
            out.push_str("\n    :relations (");
            out.push_str(
                &program
                    .constraints
                    .relations
                    .iter()
                    .map(|relation| emit_relation_constraint(relation, &param_names))
                    .collect::<Vec<_>>()
                    .join(" "),
            );
            out.push(')');
        }
        out.push(')');
    }
    for verify_clause in &program.constraints.verify_clauses {
        out.push_str("\n  ");
        out.push_str(&emit_verify_clause(verify_clause));
    }
    for part in &program.parts {
        if let Some(feature_decl) = program.feature_decls.get(&part.key) {
            out.push_str("\n  (feature ");
            out.push_str(&feature_decl.feature_id);
            out.push_str(" :role ");
            out.push_str(&emit_string(&feature_decl.role));
            if !feature_decl.param_keys.is_empty() {
                out.push_str(" :params (");
                out.push_str(&feature_decl.param_keys.join(" "));
                out.push(')');
            }
            out.push(' ');
            out.push_str(&emit_node(&part.root, &param_names, &BTreeMap::new()));
            out.push(')');
            continue;
        }

        out.push_str("\n  (part ");
        out.push_str(&part.key);
        if part.label != humanize(&part.key) {
            out.push(' ');
            out.push_str(&emit_string(&part.label));
        }
        out.push(' ');
        out.push_str(&emit_node(&part.root, &param_names, &BTreeMap::new()));
        out.push(')');
    }
    out.push_str("\n)");
    out
}

fn emit_metadata_value(value: &CoreMetadataValue) -> String {
    match value {
        CoreMetadataValue::Text(value) => emit_string(value),
        CoreMetadataValue::Symbol(value) => value.clone(),
        CoreMetadataValue::Number(value) => emit_number(*value),
        CoreMetadataValue::Boolean(true) => "true".to_string(),
        CoreMetadataValue::Boolean(false) => "false".to_string(),
    }
}

fn emit_verify_clause(clause: &CoreVerifyClause) -> String {
    let mut sections = vec![emit_verify_section("tag", &clause.tag)];
    if let Some(intent) = &clause.intent {
        sections.push(emit_verify_section("intent", intent));
    }
    if let Some(severity) = &clause.severity {
        sections.push(emit_verify_section("severity", severity));
    }
    if let Some(condition) = &clause.when {
        sections.push(emit_verify_section("when", condition));
    }
    sections.push(emit_verify_section("metric", &clause.metric));
    sections.push(emit_verify_section("expect", &clause.expect));
    format!("(verify {})", sections.join(" "))
}

fn emit_verify_section(name: &str, section: &CoreVerifySection) -> String {
    if section.items.is_empty() {
        return format!("({name})");
    }

    format!(
        "({} {})",
        name,
        section
            .items
            .iter()
            .map(emit_verify_value)
            .collect::<Vec<_>>()
            .join(" ")
    )
}

fn emit_verify_value(value: &CoreVerifyValue) -> String {
    match value {
        CoreVerifyValue::Symbol(symbol) => symbol.clone(),
        CoreVerifyValue::Number(number) => emit_number(*number),
        CoreVerifyValue::Boolean(flag) => {
            if *flag {
                "#t".to_string()
            } else {
                "#f".to_string()
            }
        }
        CoreVerifyValue::Text(text) => emit_string(text),
        CoreVerifyValue::List(items) => format!(
            "({})",
            items
                .iter()
                .map(emit_verify_value)
                .collect::<Vec<_>>()
                .join(" ")
        ),
    }
}

fn emit_param(param: &CoreParameter) -> String {
    let mut out = match param.kind {
        CoreParameterKind::Number => format!(
            "(number {} {}",
            param.key,
            emit_param_value(&param.default_value)
        ),
        CoreParameterKind::Boolean => format!(
            "(toggle {} {}",
            param.key,
            emit_param_value(&param.default_value)
        ),
        CoreParameterKind::Choice => format!(
            "(select {} {}",
            param.key,
            emit_param_value(&param.default_value)
        ),
        CoreParameterKind::Image => format!(
            "(image {} {}",
            param.key,
            emit_param_value(&param.default_value)
        ),
        CoreParameterKind::Text => format!(
            "(text-param {} {}",
            param.key,
            emit_param_value(&param.default_value)
        ),
    };
    if param.label != humanize(&param.key) {
        out.push_str(" :label ");
        out.push_str(&emit_string(&param.label));
    }
    if let Some(min) = param.constraints.min {
        out.push_str(&format!(" :min {}", emit_number(min)));
    }
    if let Some(max) = param.constraints.max {
        out.push_str(&format!(" :max {}", emit_number(max)));
    }
    if let Some(step) = param.constraints.step {
        out.push_str(&format!(" :step {}", emit_number(step)));
    }
    if let Some(unit) = &param.constraints.unit {
        out.push_str(" :unit ");
        out.push_str(&emit_string(unit));
    }
    if param.frozen {
        out.push_str(" :frozen #t");
    }
    if !param.constraints.choices.is_empty() {
        out.push_str(" :options (");
        let rendered = param
            .constraints
            .choices
            .iter()
            .map(|choice| {
                format!(
                    "({} {})",
                    emit_string(&choice.label),
                    emit_param_value(&choice.value)
                )
            })
            .collect::<Vec<_>>()
            .join(" ");
        out.push_str(&rendered);
        out.push(')');
    }
    out.push(')');
    out
}

fn emit_param_value(value: &CoreParameterValue) -> String {
    match value {
        CoreParameterValue::Number(n) => emit_number(*n),
        CoreParameterValue::Boolean(flag) => {
            if *flag {
                "#t".to_string()
            } else {
                "#f".to_string()
            }
        }
        CoreParameterValue::Text(text)
        | CoreParameterValue::Choice(text)
        | CoreParameterValue::Image(text) => emit_string(text),
    }
}

fn emit_relation_constraint(
    relation: &CoreRelationConstraint,
    param_names: &BTreeMap<u64, String>,
) -> String {
    format!(
        "({} {} {})",
        relation.operator.as_str(),
        emit_relation_operand(&relation.left, param_names),
        emit_relation_operand(&relation.right, param_names)
    )
}

fn emit_relation_operand(
    operand: &CoreRelationOperand,
    param_names: &BTreeMap<u64, String>,
) -> String {
    match operand {
        CoreRelationOperand::Parameter(param_id) => param_names
            .get(&param_id.raw())
            .cloned()
            .unwrap_or_else(|| format!("p{}", param_id.raw())),
        CoreRelationOperand::Number(value) => emit_number(*value),
        CoreRelationOperand::Expr { op, args } => {
            let rendered = args
                .iter()
                .map(|arg| emit_relation_operand(arg, param_names))
                .collect::<Vec<_>>()
                .join(" ");
            format!("({} {})", op.as_str(), rendered)
        }
    }
}

fn emit_local_identifier(name: &str) -> String {
    const HYGIENIC_PREFIX: &str = "ecky-hygienic-x";
    if let Some(wrapped) = name.strip_prefix("##").and_then(|name| {
        let encoded = name.strip_prefix(HYGIENIC_PREFIX)?;
        let delimiter = encoded.rfind('x')?;
        encoded[delimiter + 1..]
            .chars()
            .all(|ch| ch.is_ascii_digit())
            .then(|| &name[..HYGIENIC_PREFIX.len() + delimiter + 1])
    }) {
        return wrapped.to_string();
    }
    if !name.contains('#') {
        return name.to_string();
    }

    let mut encoded = String::with_capacity(name.len() * 2);
    for byte in name.as_bytes() {
        use std::fmt::Write as _;
        write!(&mut encoded, "{byte:02x}").expect("writing to String cannot fail");
    }
    format!("{HYGIENIC_PREFIX}{encoded}x")
}

fn emit_node(
    node: &CoreNode,
    param_names: &BTreeMap<u64, String>,
    node_names: &BTreeMap<u64, String>,
) -> String {
    match &node.kind {
        CoreNodeKind::Literal(CoreLiteral::Number(n)) => emit_number(*n),
        CoreNodeKind::Literal(CoreLiteral::Boolean(flag)) => {
            if *flag {
                "#t".to_string()
            } else {
                "#f".to_string()
            }
        }
        CoreNodeKind::Literal(CoreLiteral::Text(text)) => emit_string(text),
        CoreNodeKind::Literal(CoreLiteral::Symbol(symbol)) => match symbol {
            CoreSymbol::Start => "start".to_string(),
            CoreSymbol::End => "end".to_string(),
            CoreSymbol::Xy => "xy".to_string(),
            CoreSymbol::Yz => "yz".to_string(),
            CoreSymbol::Xz => "xz".to_string(),
            CoreSymbol::Min => "min".to_string(),
            CoreSymbol::Center => "center".to_string(),
            CoreSymbol::Max => "max".to_string(),
        },
        CoreNodeKind::Literal(CoreLiteral::Point2(point)) => {
            format!("({} {})", emit_number(point[0]), emit_number(point[1]))
        }
        CoreNodeKind::Literal(CoreLiteral::Point3(point)) => format!(
            "({} {} {})",
            emit_number(point[0]),
            emit_number(point[1]),
            emit_number(point[2])
        ),
        CoreNodeKind::Reference(CoreReference::Local(name)) => emit_local_identifier(name),
        CoreNodeKind::Reference(CoreReference::Parameter(id)) => param_names
            .get(&id.raw())
            .cloned()
            .unwrap_or_else(|| "param-ref".to_string()),
        CoreNodeKind::Reference(CoreReference::Node(id)) => node_names
            .get(&id.raw())
            .map(|name| emit_local_identifier(name))
            .unwrap_or_else(|| "node-ref".to_string()),
        CoreNodeKind::Reference(CoreReference::Part(_)) => "part-ref".to_string(),
        CoreNodeKind::Build { bindings, result } => {
            let mut nested = node_names.clone();
            for binding in bindings {
                nested.insert(binding.value.id.raw(), binding.name.clone());
            }
            let rendered = bindings
                .iter()
                .map(|binding| {
                    format!(
                        "(shape {} {})",
                        emit_local_identifier(&binding.name),
                        emit_node(&binding.value, param_names, &nested)
                    )
                })
                .chain(std::iter::once(format!(
                    "(result {})",
                    emit_node(result, param_names, &nested)
                )))
                .collect::<Vec<_>>()
                .join(" ");
            format!("(build {})", rendered)
        }
        CoreNodeKind::Call { op, args, keywords } => {
            let mut items = vec![emit_operation(op)];
            items.extend(
                args.iter()
                    .map(|arg| emit_node(arg, param_names, node_names)),
            );
            for keyword in keywords {
                items.push(format!(":{}", keyword.name));
                items.push(emit_node(keyword.source_node(), param_names, node_names));
            }
            format!("({})", items.join(" "))
        }
        CoreNodeKind::Range { start, end } => format!(
            "(range {} {})",
            emit_node(start, param_names, node_names),
            emit_node(end, param_names, node_names)
        ),
        CoreNodeKind::Map {
            params,
            sources,
            body,
        } => {
            let params = params
                .iter()
                .map(|name| emit_local_identifier(name))
                .collect::<Vec<_>>()
                .join(" ");
            let mut items = vec![format!(
                "(lambda ({}) {})",
                params,
                emit_node(body, param_names, node_names)
            )];
            items.extend(
                sources
                    .iter()
                    .map(|source| emit_node(source, param_names, node_names)),
            );
            format!("(map {})", items.join(" "))
        }
        CoreNodeKind::Apply { op, args, list } => {
            let mut items = vec!["apply".to_string(), emit_operation(op)];
            items.extend(
                args.iter()
                    .map(|arg| emit_node(arg, param_names, node_names)),
            );
            items.push(emit_node(list, param_names, node_names));
            format!("({})", items.join(" "))
        }
        CoreNodeKind::List(items) => {
            format!(
                "({})",
                items
                    .iter()
                    .map(|item| emit_node(item, param_names, node_names))
                    .collect::<Vec<_>>()
                    .join(" ")
            )
        }
        CoreNodeKind::Group(items) => {
            format!(
                "({})",
                items
                    .iter()
                    .map(|item| emit_node(item, param_names, node_names))
                    .collect::<Vec<_>>()
                    .join(" ")
            )
        }
        CoreNodeKind::Let { bindings, body } => {
            let rendered = bindings
                .iter()
                .map(|binding| {
                    format!(
                        "({} {})",
                        emit_local_identifier(&binding.name),
                        emit_node(&binding.value, param_names, node_names)
                    )
                })
                .collect::<Vec<_>>()
                .join(" ");
            format!(
                "(let ({}) {})",
                rendered,
                emit_node(body, param_names, node_names)
            )
        }
        CoreNodeKind::If {
            condition,
            then_branch,
            else_branch,
        } => format!(
            "(if {} {} {})",
            emit_node(condition, param_names, node_names),
            emit_node(then_branch, param_names, node_names),
            emit_node(else_branch, param_names, node_names)
        ),
    }
}

fn emit_operation(op: &CoreOperation) -> String {
    match op {
        CoreOperation::Primitive(CorePrimitive::Box) => "box".to_string(),
        CoreOperation::Primitive(CorePrimitive::Sphere) => "sphere".to_string(),
        CoreOperation::Primitive(CorePrimitive::Cylinder) => "cylinder".to_string(),
        CoreOperation::Primitive(CorePrimitive::Cone) => "cone".to_string(),
        CoreOperation::Primitive(CorePrimitive::Torus) => "torus".to_string(),
        CoreOperation::Primitive(CorePrimitive::Wedge) => "wedge".to_string(),
        CoreOperation::Primitive(CorePrimitive::Ellipse) => "ellipse".to_string(),
        CoreOperation::Primitive(CorePrimitive::Slot) => "slot-overall".to_string(),
        CoreOperation::Primitive(CorePrimitive::SlotArc) => "slot-arc".to_string(),
        CoreOperation::Primitive(CorePrimitive::Circle) => "circle".to_string(),
        CoreOperation::Primitive(CorePrimitive::Rectangle) => "rectangle".to_string(),
        CoreOperation::Primitive(CorePrimitive::RoundedRectangle) => "rounded-rect".to_string(),
        CoreOperation::Primitive(CorePrimitive::RoundedPolygon) => "rounded-polygon".to_string(),
        CoreOperation::Primitive(CorePrimitive::Polygon) => "polygon".to_string(),
        CoreOperation::Primitive(CorePrimitive::Profile) => "profile".to_string(),
        CoreOperation::Primitive(CorePrimitive::MakeFace) => "make-face".to_string(),
        CoreOperation::Primitive(CorePrimitive::Text) => "text".to_string(),
        CoreOperation::Primitive(CorePrimitive::Svg) => "svg".to_string(),
        CoreOperation::Primitive(CorePrimitive::Stl) => "import-stl".to_string(),
        CoreOperation::Primitive(CorePrimitive::Empty) => "empty".to_string(),
        CoreOperation::Boolean(CoreBooleanOp::Union) => "union".to_string(),
        CoreOperation::Boolean(CoreBooleanOp::Difference) => "difference".to_string(),
        CoreOperation::Boolean(CoreBooleanOp::Intersection) => "intersection".to_string(),
        CoreOperation::Boolean(CoreBooleanOp::Xor) => "xor".to_string(),
        CoreOperation::Transform(CoreTransformOp::Translate) => "translate".to_string(),
        CoreOperation::Transform(CoreTransformOp::Rotate) => "rotate".to_string(),
        CoreOperation::Transform(CoreTransformOp::Scale) => "scale".to_string(),
        CoreOperation::Transform(CoreTransformOp::Mirror) => "mirror".to_string(),
        CoreOperation::Surface(CoreSurfaceOp::Extrude) => "extrude".to_string(),
        CoreOperation::Surface(CoreSurfaceOp::Revolve) => "revolve".to_string(),
        CoreOperation::Surface(CoreSurfaceOp::Loft) => "loft".to_string(),
        CoreOperation::Surface(CoreSurfaceOp::Sweep) => "sweep".to_string(),
        CoreOperation::Surface(CoreSurfaceOp::Shell) => "shell".to_string(),
        CoreOperation::Surface(CoreSurfaceOp::Offset) => "offset".to_string(),
        CoreOperation::Surface(CoreSurfaceOp::OffsetRounded) => "offset-rounded".to_string(),
        CoreOperation::Surface(CoreSurfaceOp::Fillet) => "fillet".to_string(),
        CoreOperation::Surface(CoreSurfaceOp::Chamfer) => "chamfer".to_string(),
        CoreOperation::Surface(CoreSurfaceOp::Taper) => "taper".to_string(),
        CoreOperation::Surface(CoreSurfaceOp::Twist) => "twist".to_string(),
        CoreOperation::Surface(CoreSurfaceOp::Draft) => "draft".to_string(),
        CoreOperation::Path(CorePathOp::Polyline) => "path".to_string(),
        CoreOperation::Path(CorePathOp::BezierPath) => "bezier-path".to_string(),
        CoreOperation::Path(CorePathOp::Bspline) => "bspline".to_string(),
        CoreOperation::Array(CoreArrayOp::LinearArray) => "linear-array".to_string(),
        CoreOperation::Array(CoreArrayOp::RadialArray) => "radial-array".to_string(),
        CoreOperation::Array(CoreArrayOp::GridArray) => "grid-array".to_string(),
        CoreOperation::Array(CoreArrayOp::ArcArray) => "arc-array".to_string(),
        CoreOperation::Array(CoreArrayOp::Repeat) => "repeat".to_string(),
        CoreOperation::Array(CoreArrayOp::RepeatUnion) => "repeat-union".to_string(),
        CoreOperation::Array(CoreArrayOp::RepeatCompound) => "repeat-compound".to_string(),
        CoreOperation::Array(CoreArrayOp::RepeatPick) => "repeat-pick".to_string(),
        CoreOperation::Frame(CoreFrameOp::Plane) => "plane".to_string(),
        CoreOperation::Frame(CoreFrameOp::Location) => "location".to_string(),
        CoreOperation::Frame(CoreFrameOp::PathFrame) => "path-frame".to_string(),
        CoreOperation::Frame(CoreFrameOp::Place) => "place".to_string(),
        CoreOperation::Frame(CoreFrameOp::ClipBox) => "clip-box".to_string(),
        CoreOperation::Frame(CoreFrameOp::ClipPlane) => "clip-plane".to_string(),
        CoreOperation::Meta(CoreMetaOp::Group) => "compound".to_string(),
        CoreOperation::Meta(CoreMetaOp::Comment) => "meta".to_string(),
        CoreOperation::Meta(CoreMetaOp::Annotate) => "build".to_string(),
        CoreOperation::Custom(name) => name.clone(),
    }
}

fn emit_number(value: f64) -> String {
    if value.fract().abs() < f64::EPSILON {
        format!("{}", value as i64)
    } else {
        format!("{}", value)
    }
}

fn emit_string(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

fn humanize(key: &str) -> String {
    let mut out = String::new();
    for (index, chunk) in key
        .split(['-', '_'])
        .filter(|chunk| !chunk.is_empty())
        .enumerate()
    {
        if index > 0 {
            out.push(' ');
        }
        let mut chars = chunk.chars();
        if let Some(first) = chars.next() {
            out.extend(first.to_uppercase());
        }
        out.extend(chars);
    }
    if out.is_empty() {
        key.to_string()
    } else {
        out
    }
}

fn normalize_keyword(name: &str) -> String {
    if let Some(stripped) = name.strip_prefix("#:") {
        format!(":{}", stripped)
    } else {
        name.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expanded_source_wrapper_preserves_utf8_labels_and_byte_offsets() {
        let source = "(select mode \"scales\" :label \"Узор\")";
        let (wrapped, offsets) = wrap_expanded_ast_source(source);
        assert!(wrapped.ends_with("(select mode \"scales\" #:label \"Узор\")"));
        assert_eq!(offsets.len(), wrapped.len() + 1);
        assert_eq!(offsets.last().copied(), Some(source.len() as u32));
    }

    #[test]
    fn compiles_parameter_dependent_flat_map_without_eager_evaluation() {
        let program = compile_to_core_program_from_expanded_ast(
            r#"(model (params (number count 3) (number pitch 8mm))
              (part points (path (flat-map
                (lambda (i) (list (list (* i pitch) 0 0) (list (* i pitch) pitch 0)))
                (range count)))))"#,
        )
        .expect("dynamic flat-map must retain its parameter references");
        assert_eq!(program.parameters.len(), 2);
        let names = program
            .parameters
            .iter()
            .map(|p| (p.id.raw(), p.key.clone()))
            .collect();
        let emitted = emit_node(&program.parts[0].root, &names, &BTreeMap::new());
        assert!(emitted.contains("(range 0 count)"), "{emitted}");
        assert!(emitted.contains("pitch"), "{emitted}");
    }

    use crate::ecky_core_ir::{
        CoreArrayOp, CoreFrameOp, CoreKeywordValue, CoreNodeKind, CoreOperation, CorePathOp,
        CorePrimitive, CoreReference, CoreSurfaceOp, CoreSymbol,
    };

    #[cfg(feature = "workspace-fixtures")]
    static SOURCE_FILE_ID_RE: std::sync::LazyLock<Regex> =
        std::sync::LazyLock::new(|| Regex::new(r"SourceFileId\(\s*\d+,?\s*\)").unwrap());
    #[cfg(feature = "workspace-fixtures")]
    static SOURCE_SPAN_RE: std::sync::LazyLock<Regex> = std::sync::LazyLock::new(|| {
        Regex::new(
            r"SourceSpan\s*\{\s*file:\s*(?:Some\(SourceFileId\(_\)\)|None),\s*start:\s*\d+,\s*end:\s*\d+,\s*\}",
        )
        .unwrap()
    });

    #[cfg(feature = "workspace-fixtures")]
    fn repository_root() -> std::path::PathBuf {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
    }

    #[test]
    fn blocks_mutation_surface() {
        let err =
            compile_to_core_program("(define x 1) (set! x 2) (model (part body (box 1 1 1)))")
                .expect_err("set! blocked");
        assert!(err.to_string().contains("set!"));
    }

    #[test]
    fn rejects_deep_source_before_steel_lowering() {
        let depth = ECKY_SOURCE_MAX_PAREN_DEPTH + 1;
        let source = format!("{}{}", "(".repeat(depth), ")".repeat(depth));
        let err = compile_to_core_program(&source).expect_err("deep source rejected");

        assert_eq!(err.kind, CompilerErrorKind::UnsupportedFeature);
        assert!(err.message.contains("before Steel lowering"), "{}", err);
        assert!(err.message.contains("nesting depth"), "{}", err);
    }

    #[test]
    fn source_budget_errors_do_not_fallback_to_legacy() {
        let depth = ECKY_SOURCE_MAX_PAREN_DEPTH + 1;
        let source = format!("{}{}", "(".repeat(depth), ")".repeat(depth));
        let result = try_compile_to_core_program(&source).expect("budget error is authoritative");
        let err = result.expect_err("deep source rejected");

        assert!(
            err.message.contains("before Steel lowering"),
            "{}",
            err.message
        );
    }

    #[test]
    fn compiles_wide_let_source_on_guarded_stack() {
        let bindings = (0..220)
            .map(|index| format!("(v{index} {index}.0)"))
            .collect::<Vec<_>>()
            .join(" ");
        let source = format!("(model (part body (let* ({bindings}) (box v1 v2 v3))))");
        let program = compile_to_core_program(&source).expect("wide let compiles");

        assert_eq!(program.parts.len(), 1);
    }

    #[test]
    fn expanded_ast_gate_allows_structural_surface_forms() {
        assert!(can_use_expanded_ast(
            "(model (params (toggle raised true)) (part body (let ((lift (if raised 3 1))) (translate 0 0 lift (box 10 10 10)))))"
        ));
        assert!(can_use_expanded_ast(
            "(define base-radius 14) (model (params (number radius base-radius)) (part body (circle radius)))"
        ));
        assert!(can_use_expanded_ast(
            "(define (cup-body radius height) (extrude (circle radius) height)) (model (part body (cup-body 12 30)))"
        ));
        assert!(can_use_expanded_ast(
            "(model (part body (build (shape pts (map (lambda (i) (list i (+ i 1))) (range 0 3))) (result (polygon pts)))))"
        ));
    }

    #[test]
    fn compiles_let_and_if_source_via_expanded_ast_path() {
        let program = compile_to_core_program_from_expanded_ast(
            "(model (params (toggle raised true)) (part body (let ((lift (if raised 3 1))) (translate 0 0 lift (box 10 10 10)))))",
        )
        .expect("compile");
        let root = &program.parts[0].root;
        let CoreNodeKind::Let { bindings, body } = &root.kind else {
            panic!("expected let node, got {:?}", root.kind);
        };
        assert_eq!(bindings.len(), 1);
        assert!(matches!(bindings[0].value.kind, CoreNodeKind::If { .. }));
        assert!(matches!(body.kind, CoreNodeKind::Call { .. }));
    }

    #[test]
    fn compiles_let_star_source_via_expanded_ast_path() {
        let program = compile_to_core_program_from_expanded_ast(
            "(model (part body (let* ((a 2) (b (+ a 1))) (translate b 0 0 (box 10 10 10)))))",
        )
        .expect("compile");
        let root = &program.parts[0].root;
        let CoreNodeKind::Let { bindings, body } = &root.kind else {
            panic!("expected outer let node, got {:?}", root.kind);
        };
        assert_eq!(bindings.len(), 1);
        assert!(
            bindings[0].name.contains('a'),
            "expected hygienic outer binding for a, got {}",
            bindings[0].name
        );
        let CoreNodeKind::Let {
            bindings: inner_bindings,
            body: inner_body,
        } = &body.kind
        else {
            panic!("expected nested let node, got {:?}", body.kind);
        };
        assert_eq!(inner_bindings.len(), 1);
        assert!(
            inner_bindings[0].name.contains('b'),
            "expected hygienic inner binding for b, got {}",
            inner_bindings[0].name
        );
        let CoreNodeKind::Call { .. } = &inner_body.kind else {
            panic!("expected translate call, got {:?}", inner_body.kind);
        };
    }

    #[test]
    fn splices_begin_model_clauses_via_expanded_ast_path() {
        let program = compile_to_core_program_from_expanded_ast(
            r#"
            (model
              (begin
                (params (number width 12))
                (meta source "fixture")
                (part body (box width 2 3))
                (part cap (sphere 4))))
            "#,
        )
        .expect("compile");

        assert_eq!(program.parameters.len(), 1);
        assert_eq!(program.parameters[0].key, "width");
        assert_eq!(program.parts.len(), 2);
        assert_eq!(program.parts[0].key, "body");
        assert_eq!(program.parts[1].key, "cap");
    }

    #[test]
    fn splices_let_model_clauses_via_expanded_ast_path() {
        let program = compile_to_core_program_from_expanded_ast(
            r#"
            (model
              (let ((default-width 18)
                    (body-depth 5))
                (params (number width default-width))
                (part body (box width body-depth 3))))
            "#,
        )
        .expect("compile");

        assert_eq!(program.parameters.len(), 1);
        assert!(matches!(
            program.parameters[0].default_value,
            crate::ecky_core_ir::CoreParameterValue::Number(18.0)
        ));
        assert_eq!(program.parts.len(), 1);
        let CoreNodeKind::Call { op, args, .. } = &program.parts[0].root.kind else {
            panic!("expected box call, got {:?}", program.parts[0].root.kind);
        };
        assert!(matches!(op, CoreOperation::Primitive(CorePrimitive::Box)));
        assert!(matches!(
            args[0].kind,
            CoreNodeKind::Reference(CoreReference::Parameter(_))
        ));
        assert!(matches!(
            args[1].kind,
            CoreNodeKind::Literal(crate::ecky_core_ir::CoreLiteral::Number(5.0))
        ));
    }

    #[test]
    fn splices_let_star_model_clauses_via_runtime_path() {
        let program = compile_to_core_program_via_runtime(
            r#"
            (model
              (let* ((default-width 11)
                     (body-depth (+ default-width 4)))
                (params (number width default-width))
                (part body (box width body-depth 3))))
            "#,
        )
        .expect("compile");

        assert_eq!(program.parameters.len(), 1);
        assert!(matches!(
            program.parameters[0].default_value,
            crate::ecky_core_ir::CoreParameterValue::Number(11.0)
        ));
        assert_eq!(program.parts.len(), 1);
        let CoreNodeKind::Call { args, .. } = &program.parts[0].root.kind else {
            panic!("expected box call, got {:?}", program.parts[0].root.kind);
        };
        assert!(matches!(
            args[1].kind,
            CoreNodeKind::Literal(crate::ecky_core_ir::CoreLiteral::Number(15.0))
        ));
    }

    #[test]
    fn splices_model_clauses_when_runtime_path_is_forced_by_user_macro() {
        let program = compile_to_core_program(
            r#"
            (define-syntax passthrough
              (syntax-rules ()
                [(_ expr) expr]))
            (model
              (let* ((default-width 9)
                     (body-depth (+ default-width 6)))
                (params (number width default-width))
                (part body (passthrough (box width body-depth 3)))))
            "#,
        )
        .expect("compile");

        assert_eq!(program.parameters.len(), 1);
        assert!(matches!(
            program.parameters[0].default_value,
            crate::ecky_core_ir::CoreParameterValue::Number(9.0)
        ));
        let CoreNodeKind::Call { args, .. } = &program.parts[0].root.kind else {
            panic!("expected box call, got {:?}", program.parts[0].root.kind);
        };
        assert!(matches!(
            args[1].kind,
            CoreNodeKind::Literal(crate::ecky_core_ir::CoreLiteral::Number(15.0))
        ));
    }

    #[test]
    fn compiles_model_level_let_star_with_computed_param_default() {
        let program = compile_to_core_program(
            r#"
            (model
              (let* ((default-r 20)
                     (default-h (* default-r 3)))
                (params (number radius default-r :label "Radius")
                        (number height default-h :label "Height"))
                (part body (cylinder radius height))))
            "#,
        )
        .expect("compile");

        assert_eq!(program.parameters.len(), 2);
        assert!(matches!(
            program.parameters[0].default_value,
            crate::ecky_core_ir::CoreParameterValue::Number(20.0)
        ));
        assert!(matches!(
            program.parameters[1].default_value,
            crate::ecky_core_ir::CoreParameterValue::Number(60.0)
        ));
        assert_eq!(program.parts.len(), 1);
    }

    #[test]
    fn compiles_repetition_dedup_model_with_define_helper_component_and_model_let_star() {
        let source = r#"
            (define (divider-depth tray_d wall)
              (- tray_d (* 2 wall)))

            (define-component divider
              ((number height 12) (number depth 34))
              (box 4 depth height))

            (model
              (let* ((tray_d 40)
                     (wall 3)
                     (pitch 18)
                     (slot_w 6)
                     (rib_h 12)
                     (divider_d (divider-depth tray_d wall)))
                (part tray
                  (difference
                    (union
                      (box 80 tray_d 18)
                      (repeat-union i 4
                        (translate (- (* i pitch) 27) 0 9
                          (divider :height rib_h :depth divider_d))))
                    (repeat-union i 4
                      (translate (- (* i pitch) 27) 0 0
                        (box slot_w 30 20)))))))
        "#;

        let expanded = compile_to_core_program(source).expect("expanded compile");
        let lowered = lower_component_definitions_source(source).expect("lowering");
        let runtime = compile_to_core_program_via_runtime(&lowered).expect("runtime compile");

        assert_eq!(expanded.parts.len(), 1);
        assert_eq!(runtime.parts.len(), 1);
        assert_eq!(expanded.parts[0].key, "tray");
        assert_eq!(runtime.parts[0].key, "tray");
    }

    #[test]
    fn compiles_preview_view_offsets_via_runtime_path() {
        let source = r#"
            (model
              (part body (box 20 20 10))
              (part lid (translate 0 0 10 (box 20 20 2)))
              (view exploded
                (offset-part lid 0 0 40)))
        "#;

        let program = compile_to_core_program(source).expect("compile");

        assert_eq!(program.preview_views.len(), 1);
        assert_eq!(program.preview_views[0].name, "exploded");
        assert_eq!(program.preview_views[0].part_offsets.len(), 1);
        assert_eq!(program.preview_views[0].part_offsets[0].part_key, "lid");
        assert_eq!(program.preview_views[0].part_offsets[0].dz, 40.0);
    }

    #[test]
    fn spliced_model_clauses_preserve_unsupported_clause_error() {
        let err = compile_to_core_program_from_expanded_ast(
            r#"
            (model
              (begin
                (bogus clause)
                (part body (box 1 1 1))))
            "#,
        )
        .expect_err("unsupported clause");

        assert!(err
            .to_string()
            .contains("Unsupported top-level model clause `bogus`."));
    }

    #[test]
    fn model_level_map_reports_clause_boundary() {
        let err = compile_to_core_program(
            r#"
            (model
              (map (lambda (i) (part body (box i 1 1))) (range 1 3)))
            "#,
        )
        .expect_err("model-level map must be rejected");

        let message = err.to_string();
        assert!(message.contains("Model children are clauses"), "{message}");
        assert!(
            message.contains(
                "Supported direct clauses: `params`, `verify`, `part`, `feature`, `meta`."
            ),
            "{message}"
        );
        assert!(
            message.contains("Supported wrappers: `begin`, `let`, `let*`."),
            "{message}"
        );
        assert!(
            message.contains("`map` belongs inside `(part ...)` geometry/list expressions."),
            "{message}"
        );
    }

    #[test]
    fn model_level_range_reports_clause_boundary() {
        let err = compile_to_core_program(
            r#"
            (model
              (range 1 3))
            "#,
        )
        .expect_err("model-level range must be rejected");

        let message = err.to_string();
        assert!(message.contains("Model children are clauses"), "{message}");
        assert!(
            message.contains(
                "Supported direct clauses: `params`, `verify`, `part`, `feature`, `meta`."
            ),
            "{message}"
        );
        assert!(
            message.contains("Supported wrappers: `begin`, `let`, `let*`."),
            "{message}"
        );
        assert!(
            message.contains("`range` belongs inside `(part ...)` geometry/list expressions."),
            "{message}"
        );
    }

    #[test]
    fn compiles_simple_value_define_via_expanded_ast_path() {
        let program = compile_to_core_program_from_expanded_ast(
            "(define base-radius 14) (model (params (number radius base-radius)) (part body (circle radius)))",
        )
        .expect("compile");

        assert_eq!(program.parameters.len(), 1);
        assert!(matches!(
            program.parameters[0].default_value,
            crate::ecky_core_ir::CoreParameterValue::Number(14.0)
        ));
    }

    #[test]
    fn compiles_simple_function_define_via_expanded_ast_path() {
        let program = compile_to_core_program_from_expanded_ast(
            "(define (cup-body radius height) (extrude (circle radius) height)) (model (part body (cup-body 12 30)))",
        )
        .expect("compile");

        let root = &program.parts[0].root;
        let CoreNodeKind::Let { bindings, body } = &root.kind else {
            panic!(
                "expected helper call to lower into let, got {:?}",
                root.kind
            );
        };
        assert_eq!(bindings.len(), 2);
        assert!(bindings[0].name.contains("radius"));
        assert!(bindings[1].name.contains("height"));
        let CoreNodeKind::Call { op, args, .. } = &body.kind else {
            panic!("expected extrude call, got {:?}", body.kind);
        };
        assert!(matches!(op, CoreOperation::Surface(CoreSurfaceOp::Extrude)));
        let CoreNodeKind::Call {
            op: circle_op,
            args: circle_args,
            ..
        } = &args[0].kind
        else {
            panic!("expected circle call, got {:?}", args[0].kind);
        };
        assert!(matches!(
            circle_op,
            CoreOperation::Primitive(CorePrimitive::Circle)
        ));
        assert!(matches!(
            circle_args[0].kind,
            CoreNodeKind::Reference(CoreReference::Local(_))
        ));
        assert!(matches!(
            args[1].kind,
            CoreNodeKind::Reference(CoreReference::Local(_))
        ));
    }

    #[test]
    fn parses_path_frame_keywords() {
        let program = compile_to_core_program(
            "(model (part body (build (shape rail (path (list 0 0 0) (list 10 0 10))) (shape frame (path-frame rail :at end)) (result frame))))",
        )
        .expect("compile");
        let root = &program.parts[0].root;
        let CoreNodeKind::Build { bindings, result } = &root.kind else {
            panic!("expected build node, got {:?}", root.kind);
        };
        assert_eq!(bindings.len(), 2);
        let CoreNodeKind::Call { op, args, keywords } = &bindings[1].value.kind else {
            panic!("expected call");
        };
        assert!(matches!(op, CoreOperation::Frame(CoreFrameOp::PathFrame)));
        assert!(matches!(
            args[0].kind,
            CoreNodeKind::Reference(CoreReference::Node(_))
        ));
        assert_eq!(keywords.len(), 1);
        assert!(matches!(
            keywords[0].source_node().kind,
            CoreNodeKind::Literal(crate::ecky_core_ir::CoreLiteral::Symbol(CoreSymbol::End))
        ));
        assert!(matches!(
            result.kind,
            CoreNodeKind::Reference(CoreReference::Node(_))
        ));
    }

    #[test]
    fn emits_typed_path_and_linear_array_ops() {
        let program = compile_to_core_program(
            "(model (part body (linear-array 2 10 0 0 (polyline (list 0 0 0) (list 1 0 0)))))",
        )
        .expect("compile");
        let root = &program.parts[0].root;
        let CoreNodeKind::Call { op, args, .. } = &root.kind else {
            panic!("expected call");
        };
        assert!(matches!(op, CoreOperation::Array(CoreArrayOp::LinearArray)));
        let CoreNodeKind::Call { op: path_op, .. } = &args[4].kind else {
            panic!("expected path call");
        };
        assert!(matches!(path_op, CoreOperation::Path(CorePathOp::Polyline)));
    }

    #[test]
    fn rounded_rect_alias_infers_sketch_kind_before_typecheck() {
        let program =
            compile_to_core_program("(model (part body (extrude (rounded_rect 20 10 2) 5)))")
                .expect("rounded_rect alias should infer sketch kind");

        let CoreNodeKind::Call { op, args, .. } = &program.parts[0].root.kind else {
            panic!(
                "expected extrude call, got {:?}",
                program.parts[0].root.kind
            );
        };
        assert!(matches!(op, CoreOperation::Surface(CoreSurfaceOp::Extrude)));
        let CoreNodeKind::Call { op: profile_op, .. } = &args[0].kind else {
            panic!("expected rounded rect profile call, got {:?}", args[0].kind);
        };
        assert!(matches!(
            profile_op,
            CoreOperation::Primitive(CorePrimitive::RoundedRectangle)
        ));
    }

    #[test]
    fn ring_alias_infers_sketch_kind_before_typecheck() {
        let program = compile_to_core_program("(model (part body (extrude (ring 20 10) 5)))")
            .expect("ring alias should infer sketch kind");

        let CoreNodeKind::Call { op, args, .. } = &program.parts[0].root.kind else {
            panic!(
                "expected extrude call, got {:?}",
                program.parts[0].root.kind
            );
        };
        assert!(matches!(op, CoreOperation::Surface(CoreSurfaceOp::Extrude)));
        let CoreNodeKind::Call {
            op: profile_op,
            keywords,
            ..
        } = &args[0].kind
        else {
            panic!("expected profile call, got {:?}", args[0].kind);
        };
        assert!(matches!(
            profile_op,
            CoreOperation::Primitive(CorePrimitive::Profile)
        ));
        assert_eq!(keywords.len(), 2);
        assert_eq!(keywords[0].name, "outer");
        assert_eq!(keywords[1].name, "holes");
    }

    #[test]
    fn polygon_rejects_known_3d_point_lists_before_lowering() {
        let literal_err = compile_to_core_program(
            r#"
            (model
              (part body
                (extrude
                  (polygon ((0 0 0) (1 0 0) (0 1 0)))
                  1)))
            "#,
        )
        .expect_err("polygon must reject literal 3D points");

        let message = literal_err.to_string();
        assert!(message.contains("polygon"), "{message}");
        assert!(message.contains("2D point list"), "{message}");
        assert!(message.contains("point3 list"), "{message}");

        let helper_err = compile_to_core_program(
            r#"
            (model
              (part body
                (extrude
                  (polygon (lorenz-points 4 0.01 10))
                  1)))
            "#,
        )
        .expect_err("polygon must reject helper-expanded 3D points");

        let message = helper_err.to_string();
        assert!(message.contains("polygon"), "{message}");
        assert!(message.contains("2D point list"), "{message}");
        assert!(message.contains("point3 list"), "{message}");
    }

    #[test]
    fn path_rejects_known_2d_point_lists_before_lowering() {
        for op in ["path", "polyline"] {
            let source = format!(
                r#"
                (model
                  (part body
                    ({} ((0 0) (1 0)))))
                "#,
                op
            );
            let err = compile_to_core_program(&source)
                .expect_err(&format!("{op} must reject literal 2D points"));

            let message = err.to_string();
            assert!(message.contains("path"), "{message}");
            assert!(message.contains("3D point list"), "{message}");
            assert!(message.contains("point2 list"), "{message}");
        }

        let helper_err = compile_to_core_program(
            r#"
            (model
              (part body
                (path (organic-loop 8 10 1 2))))
            "#,
        )
        .expect_err("path must reject helper-expanded 2D points");

        let message = helper_err.to_string();
        assert!(message.contains("path"), "{message}");
        assert!(message.contains("3D point list"), "{message}");
        assert!(message.contains("point2 list"), "{message}");
    }

    #[test]
    fn bspline_rejects_known_3d_point_lists_before_lowering() {
        let err = compile_to_core_program(
            r#"
            (model
              (part body
                (extrude
                  (bspline ((0 0 0) (1 0 0) (1 1 0) (0 1 0)))
                  1)))
            "#,
        )
        .expect_err("bspline sketch path must reject 3D points");

        let message = err.to_string();
        assert!(message.contains("bspline"), "{message}");
        assert!(message.contains("2D point list"), "{message}");
        assert!(message.contains("point3 list"), "{message}");
    }

    #[test]
    fn dynamic_point_lists_remain_permissive() {
        compile_to_core_program(
            r#"
            (model
              (params (number n 2))
              (part body
                (build
                  (shape pts
                    (map
                      (lambda (i)
                        (if (< i 1)
                          n
                          (list i 0 0)))
                      (range 0 n)))
                  (result
                    (path pts)))))
            "#,
        )
        .expect("dynamic list element kind stays unknown");
    }

    #[test]
    fn compiles_range_map_append_reverse_on_expanded_ast_path() {
        let program = compile_to_core_program_from_expanded_ast(
            r#"
            (model
              (part body
                (build
                  (shape pts
                    (append
                      (list (list 0 10))
                      (map (lambda (i)
                             (list i (+ i 10)))
                           (range 1 4))
                      (list (list 4 0))
                      (reverse
                        (map (lambda (i)
                               (list i i))
                             (range 1 4)))))
                  (result (polygon pts)))))
            "#,
        )
        .expect("compile");

        let root = &program.parts[0].root;
        let CoreNodeKind::Build { bindings, result } = &root.kind else {
            panic!("expected build node, got {:?}", root.kind);
        };
        assert_eq!(bindings.len(), 1);
        let CoreNodeKind::List(pts_items) = &bindings[0].value.kind else {
            panic!("expected appended list, got {:?}", bindings[0].value.kind);
        };
        assert_eq!(pts_items.len(), 8);
        assert!(pts_items[1..4]
            .iter()
            .all(|node| matches!(node.kind, CoreNodeKind::Let { .. })));
        let CoreNodeKind::Call { op, args, .. } = &result.kind else {
            panic!("expected polygon call, got {:?}", result.kind);
        };
        assert!(matches!(
            op,
            CoreOperation::Primitive(CorePrimitive::Polygon)
        ));
        assert!(matches!(
            args[0].kind,
            CoreNodeKind::Reference(CoreReference::Node(_))
        ));
    }

    #[test]
    fn compiles_generic_sequence_builtins_on_expanded_ast_path() {
        let program = compile_to_core_program_from_expanded_ast(
            r#"
            (model
              (part body
                (list
                  (map list (range 0 4) (range 10 12) (range 20 23))
                  (zip (range 0 3) (range 10 12))
                  (enumerate (range 5 7))
                  (linspace 0 10 3)
                  (linspace 4 8 1)
                  (flat-map (lambda (i)
                              (let ((j (+ i 10)))
                                (list i j)))
                            (range 1 3))
                  (concat-map list (range 7 9)))))
            "#,
        )
        .expect("compile");

        let root = &program.parts[0].root;
        let CoreNodeKind::List(groups) = &root.kind else {
            panic!("expected root list, got {:?}", root.kind);
        };
        assert_eq!(groups.len(), 7);

        let CoreNodeKind::List(mapped) = &groups[0].kind else {
            panic!("expected mapped list, got {:?}", groups[0].kind);
        };
        assert_eq!(mapped.len(), 2);
        assert!(mapped
            .iter()
            .all(|node| matches!(node.kind, CoreNodeKind::List(_))));

        let CoreNodeKind::List(zipped) = &groups[1].kind else {
            panic!("expected zipped list, got {:?}", groups[1].kind);
        };
        assert_eq!(zipped.len(), 2);
        assert!(zipped
            .iter()
            .all(|node| matches!(node.kind, CoreNodeKind::List(_))));

        let CoreNodeKind::List(enumerated) = &groups[2].kind else {
            panic!("expected enumerated list, got {:?}", groups[2].kind);
        };
        assert_eq!(enumerated.len(), 2);
        let CoreNodeKind::List(first_pair) = &enumerated[0].kind else {
            panic!("expected enumerate pair, got {:?}", enumerated[0].kind);
        };
        assert!(matches!(
            first_pair[0].kind,
            CoreNodeKind::Literal(crate::ecky_core_ir::CoreLiteral::Number(0.0))
        ));
        assert!(matches!(
            first_pair[1].kind,
            CoreNodeKind::Literal(crate::ecky_core_ir::CoreLiteral::Number(5.0))
        ));

        let CoreNodeKind::List(linspace) = &groups[3].kind else {
            panic!("expected linspace list, got {:?}", groups[3].kind);
        };
        assert_eq!(linspace.len(), 3);
        assert!(matches!(
            linspace[0].kind,
            CoreNodeKind::Literal(crate::ecky_core_ir::CoreLiteral::Number(0.0))
        ));
        assert!(matches!(
            linspace[1].kind,
            CoreNodeKind::Literal(crate::ecky_core_ir::CoreLiteral::Number(5.0))
        ));
        assert!(matches!(
            linspace[2].kind,
            CoreNodeKind::Literal(crate::ecky_core_ir::CoreLiteral::Number(10.0))
        ));

        let CoreNodeKind::List(singleton_linspace) = &groups[4].kind else {
            panic!("expected singleton linspace list, got {:?}", groups[4].kind);
        };
        assert_eq!(singleton_linspace.len(), 1);
        assert!(matches!(
            singleton_linspace[0].kind,
            CoreNodeKind::Literal(crate::ecky_core_ir::CoreLiteral::Number(4.0))
        ));

        let CoreNodeKind::List(flattened) = &groups[5].kind else {
            panic!("expected flat-map list, got {:?}", groups[5].kind);
        };
        assert_eq!(flattened.len(), 4);
        assert!(flattened
            .iter()
            .all(|node| matches!(node.kind, CoreNodeKind::Let { .. })));

        let CoreNodeKind::List(concat_mapped) = &groups[6].kind else {
            panic!("expected concat-map list, got {:?}", groups[6].kind);
        };
        assert_eq!(concat_mapped.len(), 2);
        assert!(matches!(
            concat_mapped[0].kind,
            CoreNodeKind::Literal(crate::ecky_core_ir::CoreLiteral::Number(7.0))
        ));
        assert!(matches!(
            concat_mapped[1].kind,
            CoreNodeKind::Literal(crate::ecky_core_ir::CoreLiteral::Number(8.0))
        ));
    }

    #[test]
    fn compiles_static_zip_destructuring_in_map_lambda() {
        let program = compile_to_core_program_from_expanded_ast(
            r#"
            (model
              (part body
                (extrude
                  (polygon
                    (map
                      (lambda ((x y))
                        (list x y))
                      (zip (range 0 3) (range 10 13))))
                  2)))
            "#,
        )
        .expect("compile static zip destructuring");

        let CoreNodeKind::Call { op, args, .. } = &program.parts[0].root.kind else {
            panic!("expected extrude, got {:?}", program.parts[0].root.kind);
        };
        assert!(matches!(op, CoreOperation::Surface(CoreSurfaceOp::Extrude)));
        let CoreNodeKind::Call {
            op: polygon_op,
            args: polygon_args,
            ..
        } = &args[0].kind
        else {
            panic!("expected polygon, got {:?}", args[0].kind);
        };
        assert!(matches!(
            polygon_op,
            CoreOperation::Primitive(CorePrimitive::Polygon)
        ));
        let CoreNodeKind::List(mapped) = &polygon_args[0].kind else {
            panic!("expected mapped point list, got {:?}", polygon_args[0].kind);
        };
        assert_eq!(mapped.len(), 3);
        for item in mapped {
            let CoreNodeKind::Let { bindings, body } = &item.kind else {
                panic!("expected destructuring let item, got {:?}", item.kind);
            };
            assert_eq!(bindings.len(), 2);
            assert!(bindings[0].name.contains("x"), "{}", bindings[0].name);
            assert!(bindings[1].name.contains("y"), "{}", bindings[1].name);
            assert!(matches!(body.kind, CoreNodeKind::List(_)));
        }
    }

    #[test]
    fn expanded_ast_zip_map_helper_keeps_symbolic_parameter_arguments() {
        let source = include_str!("../../tests/fixtures/grown-form-zip-regression.ecky");
        let error = compile_to_core_program_from_expanded_ast(source)
            .expect_err("the live source has an unsupported apply-loft call");
        assert!(
            expanded_ast_error_is_authoritative(&error),
            "valid user error must survive runtime fallback: {error}"
        );
    }

    #[test]
    fn expanded_ast_zip_map_helper_append_keeps_parameter_references() {
        let source = include_str!("../../tests/fixtures/parametric-zip-helper-append.ecky");
        compile_to_core_program_from_expanded_ast(source)
            .expect("expanded AST must retain helper parameter references in zip/map/append");
    }

    #[test]
    fn map_source_treats_three_numeric_list_values_as_sequence_not_point() {
        for sequence in ["(list 0 1)", "(list 0 0.5 1)"] {
            let source = format!(
                r#"
            (define (section i width) (box (* width (+ i 1)) 1 1))
            (model
              (params (number body-width 45))
              (part body
                (apply compound
                  (map (lambda (i) (section i body-width)) {sequence}))))
            "#
            );
            compile_to_core_program_from_expanded_ast(&source)
                .unwrap_or_else(|error| panic!("sequence {sequence} must compile: {error}"));
        }
    }

    #[test]
    fn failed_runtime_fallback_preserves_primary_parse_diagnostic() {
        let source = r#"
            (model
              (meta :title "Xeno Bloom" units strict)
              (params (number body-radius 12))
              (part body (cylinder (/ body-radius 2) 10)))
        "#;
        let error = compile_to_core_program_from_expanded_ast(source)
            .expect_err("meta clause has invalid arity");
        assert_eq!(error.kind, CompilerErrorKind::Parse);
        assert!(
            expanded_ast_error_is_authoritative(&error),
            "failed fallback must retain exact primary parse diagnostic: {error}"
        );
    }

    #[test]
    fn compiles_static_enumerate_destructuring_in_map_lambda() {
        let program = compile_to_core_program_from_expanded_ast(
            r#"
            (model
              (part body
                (apply union
                  (map
                    (lambda ((index value))
                      (translate (* index 4) value 0 (box 1 1 1)))
                    (enumerate (range 1 4))))))
            "#,
        )
        .expect("compile static enumerate destructuring");

        let CoreNodeKind::Apply { op, list, .. } = &program.parts[0].root.kind else {
            panic!("expected apply union, got {:?}", program.parts[0].root.kind);
        };
        assert!(matches!(op, CoreOperation::Boolean(CoreBooleanOp::Union)));
        let CoreNodeKind::List(mapped) = &list.kind else {
            panic!("expected mapped solids, got {:?}", list.kind);
        };
        assert_eq!(mapped.len(), 3);
        assert!(mapped
            .iter()
            .all(|item| matches!(item.kind, CoreNodeKind::Let { .. })));
    }

    #[test]
    fn dynamic_map_rejects_lambda_destructuring_with_clear_message() {
        let err = compile_to_core_program_from_expanded_ast(
            r#"
            (model
              (params (number n 3))
              (part body
                (map
                  (lambda ((x y)) (list x y))
                  (map (lambda (i) (list i i)) (range 0 n)))))
            "#,
        )
        .expect_err("dynamic destructuring requires runtime tuple access");

        let message = err.to_string();
        assert!(message.contains("`map` lambda parameter"), "{message}");
        assert!(message.contains("`zip` or static `enumerate`"), "{message}");
        assert!(message.contains("destructuring"), "{message}");
    }

    #[test]
    fn compiles_deterministic_fancy_helpers_into_portable_points() {
        let program = compile_to_core_program(
            r#"
            (model
              (params (number seed 7 :label "Seed" :min 0 :max 99))
              (part body
                (extrude
                  (polygon (organic-loop 12 20 3 seed))
                  4)))
            "#,
        )
        .expect("compile");

        assert_eq!(program.parts.len(), 1);
    }

    #[test]
    fn parses_param_unit_metadata() {
        let program = compile_to_core_program(
            r#"
            (model
              (params
                (number width 12 :unit length)
                (number sweep 90 :unit angle)
                (number scale 0.5 :unit ratio)
                (number teeth 16 :unit count)
                (select material "PLA" :unit text :options (("PLA" "PLA") ("PETG" "PETG"))))
              (part body (box width 10 2)))
            "#,
        )
        .expect("compile");

        let units = program
            .parameters
            .iter()
            .map(|param| param.constraints.unit.as_deref())
            .collect::<Vec<_>>();
        assert_eq!(
            units,
            vec![
                Some("length"),
                Some("angle"),
                Some("ratio"),
                Some("count"),
                Some("text")
            ]
        );
    }

    #[test]
    fn parses_runtime_param_unit_metadata() {
        let program = compile_to_core_program_via_runtime(
            r#"
            (model
              (params (number width 12 :unit "length"))
              (part body (box width 10 2)))
            "#,
        )
        .expect("compile");

        assert_eq!(
            program.parameters[0].constraints.unit.as_deref(),
            Some("length")
        );
    }

    #[test]
    fn normalizes_suffixed_unit_literals_in_core_nodes() {
        let program = compile_to_core_program(
            r#"
            (model
              (part body
                (rotate 0 0 0.5rad
                  (box 1in 2cm 0.5m))))
            "#,
        )
        .expect("compile suffixed unit literals");

        let source = emit_program(&program);
        assert!(source.contains("(box 25.4 20 500)"), "{source}");
        assert!(source.contains("(rotate 0 0 28.6478897565"), "{source}");
    }

    #[test]
    fn emitted_hygienic_local_names_reparse() {
        let source = r#"
            (define (cup-body radius height)
              (extrude (circle radius) height))
            (model
              (part body (cup-body 12 30)))
        "#;

        let emitted = compile_to_legacy_source(source).expect("emit expanded helper");
        assert!(
            !emitted.contains("##"),
            "emitted source leaked parser-invalid hygienic names: {emitted}"
        );
        compile_to_core_program(&emitted).expect("reparse emitted helper");
        let emitted_twice = compile_to_legacy_source(&emitted).expect("emit helper twice");
        assert_eq!(emitted_twice, emitted);
    }

    #[test]
    fn infers_param_unit_from_suffixed_default_and_bounds() {
        let program = compile_to_core_program(
            r#"
            (model
              (params
                (number width 70mm :min 40mm :max 120mm)
                (number sweep 0.5rad :min 0deg :max 90deg))
              (part body (rotate 0 0 sweep (box width 10mm 2mm))))
            "#,
        )
        .expect("compile suffixed param metadata");

        assert_eq!(
            program.parameters[0].constraints.unit.as_deref(),
            Some("length")
        );
        assert_eq!(
            program.parameters[0].default_value,
            crate::ecky_core_ir::CoreParameterValue::Number(70.0)
        );
        assert_eq!(program.parameters[0].constraints.min, Some(40.0));
        assert_eq!(program.parameters[0].constraints.max, Some(120.0));
        assert_eq!(
            program.parameters[1].constraints.unit.as_deref(),
            Some("angle")
        );
        let crate::ecky_core_ir::CoreParameterValue::Number(sweep) =
            program.parameters[1].default_value
        else {
            panic!("sweep default should be numeric");
        };
        assert!((sweep - 28.64788975654116).abs() < 1e-9, "{sweep}");
        assert_eq!(program.parameters[1].constraints.min, Some(0.0));
        assert_eq!(program.parameters[1].constraints.max, Some(90.0));
    }

    #[test]
    fn runtime_path_normalizes_suffixed_unit_literals() {
        let program = compile_to_core_program_via_runtime(
            r#"
            (model
              (params (number width 1in))
              (part body (box width 2cm 3mm)))
            "#,
        )
        .expect("runtime compile suffixed units");

        assert_eq!(
            program.parameters[0].constraints.unit.as_deref(),
            Some("length")
        );
        assert_eq!(
            program.parameters[0].default_value,
            crate::ecky_core_ir::CoreParameterValue::Number(25.4)
        );
        let source = emit_program(&program);
        assert!(source.contains("(box width 20 3)"), "{source}");
    }

    #[test]
    fn strict_units_meta_rejects_dimension_mismatch() {
        let err = compile_to_core_program(
            r#"
            (model
              (meta units strict)
              (params (number width 12mm))
              (part body (rotate 0 0 width (box 10mm 10mm 2mm))))
            "#,
        )
        .expect_err("strict units reject length as angle");

        assert_eq!(err.kind, CompilerErrorKind::TypeMismatch);
        assert!(err.message.contains("rotate"), "{}", err.message);
        assert!(err.message.contains("arg 2"), "{}", err.message);
        assert!(err.message.contains("angle"), "{}", err.message);
        assert!(err.message.contains("length"), "{}", err.message);
        assert!(err.primary_span.is_some(), "{err:?}");
    }

    #[test]
    fn units_default_remains_permissive_without_meta() {
        compile_to_core_program(
            r#"
            (model
              (params (number width 12mm))
              (part body (rotate 0 0 width (box 10mm 10mm 2mm))))
            "#,
        )
        .expect("unit dimension mismatch stays permissive by default");
    }

    #[test]
    fn emits_param_unit_metadata() {
        let source = compile_to_legacy_source(
            r#"
            (model
              (params (number sweep 90 :unit angle))
              (part body (rotate 0 0 sweep (box 10 10 2))))
            "#,
        )
        .expect("compile");

        assert!(
            source.contains("(number sweep 90 :unit \"angle\")"),
            "{source}"
        );
    }

    #[test]
    fn parses_param_relation_metadata() {
        let program = compile_to_core_program(
            r#"
            (model
              (params
                (number lens_bore_d 8)
                (number tunnel_aperture_h 10)
                :relations ((< lens_bore_d tunnel_aperture_h)))
              (part body (box lens_bore_d 2 3)))
            "#,
        )
        .expect("compile");

        assert_eq!(program.constraints.relations.len(), 1);
        assert_eq!(program.parameters[0].constraints.relations.len(), 1);
        assert_eq!(program.parameters[1].constraints.relations.len(), 1);
    }

    #[test]
    fn emits_param_relation_metadata() {
        let source = compile_to_legacy_source(
            r#"
            (model
              (params
                (number lens_bore_d 8)
                (number tunnel_aperture_h 10)
                :relations ((< lens_bore_d tunnel_aperture_h)))
              (part body (box lens_bore_d 2 3)))
            "#,
        )
        .expect("compile");

        assert!(
            source.contains(":relations ((< lens_bore_d tunnel_aperture_h))"),
            "{source}"
        );
    }

    #[test]
    fn parses_verify_clause_metadata() {
        let program = compile_to_core_program(
            r#"
            (model
              (verify
                (tag body_shell)
                (metric min_wall_thickness "body")
                (expect (>= value 2)))
              (part body (box 10 10 10)))
            "#,
        )
        .expect("compile");

        assert_eq!(program.constraints.verify_clauses.len(), 1);
        assert_eq!(
            program.constraints.verify_clauses[0],
            CoreVerifyClause {
                tag: CoreVerifySection {
                    items: vec![CoreVerifyValue::Symbol("body_shell".into())],
                },
                intent: None,
                severity: None,
                when: None,
                metric: CoreVerifySection {
                    items: vec![
                        CoreVerifyValue::Symbol("min_wall_thickness".into()),
                        CoreVerifyValue::Text("body".into()),
                    ],
                },
                expect: CoreVerifySection {
                    items: vec![CoreVerifyValue::List(vec![
                        CoreVerifyValue::Symbol(">=".into()),
                        CoreVerifyValue::Symbol("value".into()),
                        CoreVerifyValue::Number(2.0),
                    ])],
                },
            }
        );
    }

    #[test]
    fn parses_runtime_verify_clause_metadata() {
        let program = compile_to_core_program_via_runtime(
            r#"
            (model
              (verify
                (tag body_shell)
                (metric min_wall_thickness "body")
                (expect (>= value 2)))
              (part body (box 10 10 10)))
            "#,
        )
        .expect("compile");

        assert_eq!(program.constraints.verify_clauses.len(), 1);
        assert_eq!(
            program.constraints.verify_clauses[0].metric.items,
            vec![
                CoreVerifyValue::Symbol("min_wall_thickness".into()),
                CoreVerifyValue::Text("body".into()),
            ]
        );
    }

    #[test]
    fn emits_verify_clause_metadata() {
        let source = compile_to_legacy_source(
            r#"
            (model
              (verify
                (tag body_shell)
                (metric min_wall_thickness "body")
                (expect (>= value 2)))
              (part body (box 10 10 10)))
            "#,
        )
        .expect("compile");

        assert!(
            source.contains(
                "(verify (tag body_shell) (metric min_wall_thickness \"body\") (expect (>= value 2)))"
            ),
            "{source}"
        );
    }

    #[test]
    fn roundtrips_verify_clause_metadata() {
        let source = compile_to_legacy_source(
            r#"
            (model
              (verify
                (tag body_shell)
                (metric min_wall_thickness "body")
                (expect (>= value 2)))
              (part body (box 10 10 10)))
            "#,
        )
        .expect("compile");

        let reparsed = compile_to_core_program(&source).expect("reparse emitted verify");
        assert_eq!(reparsed.constraints.verify_clauses.len(), 1);
        assert_eq!(
            reparsed.constraints.verify_clauses[0].expect.items,
            vec![CoreVerifyValue::List(vec![
                CoreVerifyValue::Symbol(">=".into()),
                CoreVerifyValue::Symbol("value".into()),
                CoreVerifyValue::Number(2.0),
            ])]
        );
    }

    #[test]
    fn roundtrips_extended_verify_sections_in_canonical_order() {
        let source = compile_to_legacy_source(
            r#"
            (model
              (params (toggle assembly-preview #f))
              (verify
                (expect connected (= 1))
                (when (and assembly-preview (not #f)))
                (severity warning)
                (metric connected (stl connected-component-count))
                (intent "Assembly must remain connected")
                (tag assembly-connected))
              (part body (box 10 10 10)))
            "#,
        )
        .expect("compile extended verify");

        assert!(source.contains(
            "(verify (tag assembly-connected) (intent \"Assembly must remain connected\") (severity warning) (when (and assembly-preview (not #f))) (metric connected (stl connected-component-count)) (expect connected (= 1)))"
        ), "{source}");
        let reparsed = compile_to_core_program(&source).expect("reparse extended verify");
        let clause = &reparsed.constraints.verify_clauses[0];
        assert_eq!(
            clause.intent.as_ref().unwrap().items,
            vec![CoreVerifyValue::Text(
                "Assembly must remain connected".into()
            )]
        );
        assert_eq!(
            clause.severity.as_ref().unwrap().items,
            vec![CoreVerifyValue::Symbol("warning".into())]
        );
        assert!(clause.when.is_some());
    }

    #[test]
    fn compiles_parametric_model_with_when_and_keyword_when_in_verify() {
        let program = compile_to_core_program(
            r#"
            (model
              (params
                (number width 20mm :min 10 :max 60)
                (toggle assembly-preview #f)
                (toggle show-lid #t))
              (verify
                (tag solid-connected)
                (when (not assembly-preview))
                (metric connected (stl connected-component-count))
                (expect connected (= 1)))
              (verify
                (tag lid-connected)
                (when (and (not assembly-preview) show-lid))
                (metric connected (stl connected-component-count))
                (expect connected (= 1)))
              (verify
                (tag kw-when-check)
                :when (or assembly-preview show-lid)
                (metric connected (stl connected-component-count))
                (expect connected (= 1)))
              (part body (box (+ width 2) 10 10)))
            "#,
        )
        .expect(
            "parametric model with (when ...) and :when in verify must compile via expanded AST",
        );

        assert_eq!(program.constraints.verify_clauses.len(), 3);
        assert!(program.constraints.verify_clauses[0].when.is_some());
        assert!(program.constraints.verify_clauses[1].when.is_some());
        assert!(program.constraints.verify_clauses[2].when.is_some());
    }

    #[test]
    fn compiles_and_roundtrips_arithmetic_expressions_in_param_relations() {
        let source = r#"
            (model
              (params
                (number lip-overlap 2.5mm :min 0.5 :max 5)
                (number slot-clearance-xy 0.35mm :min 0.1 :max 1.5)
                (number width 20mm :min 10 :max 60)
                (number wall 2mm :min 1 :max 10)
                :relations ((< (+ lip-overlap slot-clearance-xy) 6.5)
                            (> (- width (* 2 wall)) 4)))
              (part body (box width 10 10)))
        "#;
        let program = compile_to_core_program(source).expect("compile relation expressions");
        assert_eq!(program.constraints.relations.len(), 2);

        let lip = program
            .parameters
            .iter()
            .find(|p| p.key == "lip-overlap")
            .expect("lip-overlap");
        assert_eq!(lip.constraints.relations.len(), 1);
        let wall = program
            .parameters
            .iter()
            .find(|p| p.key == "wall")
            .expect("wall");
        assert_eq!(wall.constraints.relations.len(), 1);

        let values = HashMap::from([
            (lip.id, 2.5),
            (
                program
                    .parameters
                    .iter()
                    .find(|p| p.key == "slot-clearance-xy")
                    .unwrap()
                    .id,
                0.35,
            ),
        ]);
        let lhs = program.constraints.relations[0]
            .left
            .eval(&|id| Ok(values[&id]))
            .expect("eval lhs");
        assert!((lhs - 2.85).abs() < 1e-9);

        let emitted = compile_to_legacy_source(source).expect("emit relation expressions");
        assert!(
            emitted.contains("(< (+ lip-overlap slot-clearance-xy) 6.5)"),
            "{emitted}"
        );
        assert!(emitted.contains("(> (- width (* 2 wall)) 4)"), "{emitted}");
        let reparsed = compile_to_core_program(&emitted).expect("reparse emitted relations");
        assert_eq!(
            reparsed.constraints.relations,
            program.constraints.relations
        );
    }

    #[test]
    fn rejects_duplicate_and_unknown_verify_sections() {
        for (section, expected) in [
            ("(tag duplicate)", "Duplicate verify section `tag`."),
            ("(manual nope)", "Unknown verify section `manual`."),
        ] {
            let source = format!(
                "(model (verify (tag check) {section} (metric value (stl connected-component-count)) (expect value (= 1))) (part body (box 1 1 1)))"
            );
            let error = compile_to_core_program(&source).expect_err("invalid verify rejected");
            assert!(error.to_string().contains(expected), "{error}");
        }
    }

    #[test]
    fn parses_feature_metadata() {
        let program = compile_to_core_program(
            r#"
            (model
              (params (number width 12))
              (feature body :role shell :params (width) (box width 8 6)))
            "#,
        )
        .expect("compile");

        let feature = program.feature_decls.get("body").expect("feature metadata");
        assert_eq!(feature.feature_id, "body");
        assert_eq!(feature.role, "shell");
        assert_eq!(feature.param_keys, vec!["width"]);
    }

    #[test]
    fn parses_runtime_feature_metadata() {
        let program = compile_to_core_program_via_runtime(
            r#"
            (model
              (params (number width 12))
              (feature body :role "shell" :params (width) (box width 8 6)))
            "#,
        )
        .expect("compile");

        let feature = program.feature_decls.get("body").expect("feature metadata");
        assert_eq!(feature.feature_id, "body");
        assert_eq!(feature.role, "shell");
        assert_eq!(feature.param_keys, vec!["width"]);
    }

    #[test]
    fn emits_feature_metadata() {
        let source = compile_to_legacy_source(
            r#"
            (model
              (params (number width 12))
              (feature body :role shell :params (width) (box width 8 6)))
            "#,
        )
        .expect("compile");

        assert!(
            source.contains("(feature body :role \"shell\" :params (width)"),
            "{source}"
        );
    }

    #[test]
    fn parses_verify_metadata() {
        let program = compile_to_core_program(
            r#"
            (model
              (verify
                (tag front_entrance body.front_window_1)
                (metric front_overlap (projection-overlap lid.front_skirt body.front_window_1 :axis x))
                (expect front_overlap (> 3)))
              (part body (box 10 8 6)))
            "#,
        )
        .expect("compile");

        assert_eq!(program.constraints.verify_clauses.len(), 1);
        let clause = &program.constraints.verify_clauses[0];
        assert_eq!(
            clause.tag.items,
            vec![
                CoreVerifyValue::Symbol("front_entrance".into()),
                CoreVerifyValue::Symbol("body.front_window_1".into()),
            ]
        );
        assert_eq!(
            clause.metric.items,
            vec![
                CoreVerifyValue::Symbol("front_overlap".into()),
                CoreVerifyValue::List(vec![
                    CoreVerifyValue::Symbol("projection-overlap".into()),
                    CoreVerifyValue::Symbol("lid.front_skirt".into()),
                    CoreVerifyValue::Symbol("body.front_window_1".into()),
                    CoreVerifyValue::Symbol("#:axis".into()),
                    CoreVerifyValue::Symbol("x".into()),
                ]),
            ]
        );
        assert_eq!(
            clause.expect.items,
            vec![
                CoreVerifyValue::Symbol("front_overlap".into()),
                CoreVerifyValue::List(vec![
                    CoreVerifyValue::Symbol(">".into()),
                    CoreVerifyValue::Number(3.0),
                ]),
            ]
        );
    }

    #[test]
    fn parses_runtime_verify_metadata() {
        let program = compile_to_core_program_via_runtime(
            r#"
            (model
              (verify
                (tag front_entrance body.front_window_1)
                (metric front_overlap (projection-overlap lid.front_skirt body.front_window_1 :axis x))
                (expect front_overlap (> 3)))
              (part body (box 10 8 6)))
            "#,
        )
        .expect("compile");

        assert_eq!(program.constraints.verify_clauses.len(), 1);
    }

    #[test]
    fn emits_verify_metadata() {
        let source = compile_to_legacy_source(
            r#"
            (model
              (verify
                (tag front_entrance body.front_window_1)
                (metric front_overlap (projection-overlap lid.front_skirt body.front_window_1 :axis x))
                (expect front_overlap (> 3)))
              (part body (box 10 8 6)))
            "#,
        )
        .expect("compile");

        assert!(
            source.contains(
                "(verify (tag front_entrance body.front_window_1) (metric front_overlap (projection-overlap lid.front_skirt body.front_window_1 #:axis x)) (expect front_overlap (> 3)))"
            ),
            "{source}"
        );
    }

    #[test]
    fn rejects_empty_verify_metadata() {
        let err = compile_to_core_program(
            r#"
            (model
              (verify)
              (part body (box 10 8 6)))
            "#,
        )
        .expect_err("empty verify rejected");

        assert!(err
            .to_string()
            .contains("Verify clause requires `(tag ...)`."));
    }

    #[test]
    fn rejects_nested_verify_metadata() {
        let err = compile_to_core_program(
            r#"
            (model
              (part body
                (union
                  (verify
                    (tag front_entrance body.front_window_1)
                    (metric front_overlap (projection-overlap lid.front_skirt body.front_window_1 :axis x))
                    (expect front_overlap (> 3)))
                  (box 10 8 6))))
            "#,
        )
        .expect_err("nested verify rejected");

        assert!(matches!(
            err.kind,
            CompilerErrorKind::UnsupportedFeature | CompilerErrorKind::Parse
        ));
    }

    #[test]
    fn compiles_organic_loop_bspline_fixture_with_seeded_closed_profile() {
        let program = compile_to_core_program_from_expanded_ast(
            r#"
            (model
              (params (number seed 17 :label "Seed" :min 0 :max 99))
              (part body
                (let ((rim (organic-loop 24 22 4 seed)))
                  (extrude
                    (bspline rim :closed #t)
                    6))))
            "#,
        )
        .expect("compile organic bspline fixture");

        assert_eq!(program.parameters.len(), 1);
        assert_eq!(program.parts.len(), 1);
        let CoreNodeKind::Let { bindings, body } = &program.parts[0].root.kind else {
            panic!(
                "expected seeded rim let, got {:?}",
                program.parts[0].root.kind
            );
        };
        assert_eq!(bindings.len(), 1);
        assert!(bindings[0].name.contains("rim"), "{}", bindings[0].name);
        assert_point_list(&bindings[0].value, 24, CoreValueKind::Point2, "organic rim");
        assert_eq!(count_custom_calls(&bindings[0].value, "hash-signed"), 48);

        let CoreNodeKind::Call { op, args, .. } = &body.kind else {
            panic!("expected extrude body, got {:?}", body.kind);
        };
        assert!(matches!(op, CoreOperation::Surface(CoreSurfaceOp::Extrude)));
        let CoreNodeKind::Call {
            op: bspline_op,
            args: bspline_args,
            keywords,
        } = &args[0].kind
        else {
            panic!("expected bspline profile, got {:?}", args[0].kind);
        };
        assert!(matches!(
            bspline_op,
            CoreOperation::Path(CorePathOp::Bspline)
        ));
        assert!(matches!(
            bspline_args[0].kind,
            CoreNodeKind::Reference(CoreReference::Local(ref name)) if name == &bindings[0].name
        ));
        let closed = keywords
            .iter()
            .find(|keyword| keyword.name == "closed")
            .expect("closed keyword");
        assert!(matches!(
            closed.source_node().kind,
            CoreNodeKind::Literal(CoreLiteral::Boolean(true))
        ));
    }

    #[test]
    fn compiles_voronoi_cell_fixture_for_sites_and_perforated_panel() {
        let program = compile_to_core_program_from_expanded_ast(
            r#"
            (model
              (params
                (number seed 23 :label "Seed" :min 0 :max 99)
                (number cell-count 12 :label "Cell count" :min 4 :max 24 :step 1))
              (part sites
                (extrude
                  (polygon (voronoi-cells 3 4 14 12 2 seed))
                  1))
              (part panel
                (build
                  (shape plate (box 72 48 4 :align '(center center min)))
                  (result
                    (difference
                      plate
                      (apply union
                        (map
                          (lambda (cell)
                            (let* ((col (- cell (* 4 (floor (/ cell 4)))))
                                   (row (floor (/ cell 4)))
                                   (x (* (- col 1.5) 14))
                                   (y (* (- row 1.0) 12))
                                   (jx (+ x (* 2.4 (hash-signed col row seed))))
                                   (jy (+ y (* 2.4 (hash-signed (+ col 19.19) (+ row 7.73) seed))))
                                   (r (+ 2.2 (* 1.1 (voronoi2 (/ jx 14.0) (/ jy 12.0) seed)))))
                              (translate jx jy 0
                                (cylinder r 8))))
                          (range 0 cell-count))))))))
            "#,
        )
        .expect("compile voronoi cell fixture");

        assert_eq!(program.parts.len(), 2);
        let CoreNodeKind::Call {
            op: site_extrude,
            args: site_args,
            ..
        } = &program.parts[0].root.kind
        else {
            panic!(
                "expected sites extrude, got {:?}",
                program.parts[0].root.kind
            );
        };
        assert!(matches!(
            site_extrude,
            CoreOperation::Surface(CoreSurfaceOp::Extrude)
        ));
        let CoreNodeKind::Call {
            op: polygon_op,
            args: polygon_args,
            ..
        } = &site_args[0].kind
        else {
            panic!("expected polygon sites, got {:?}", site_args[0].kind);
        };
        assert!(matches!(
            polygon_op,
            CoreOperation::Primitive(CorePrimitive::Polygon)
        ));
        assert_point_list(&polygon_args[0], 12, CoreValueKind::Point2, "voronoi sites");
        assert_eq!(count_custom_calls(&polygon_args[0], "hash-signed"), 24);

        let CoreNodeKind::Build { bindings, result } = &program.parts[1].root.kind else {
            panic!("expected panel build, got {:?}", program.parts[1].root.kind);
        };
        assert_eq!(bindings.len(), 1);
        let CoreNodeKind::Call {
            op: difference_op,
            args: difference_args,
            ..
        } = &result.kind
        else {
            panic!("expected panel difference, got {:?}", result.kind);
        };
        assert!(matches!(
            difference_op,
            CoreOperation::Boolean(CoreBooleanOp::Difference)
        ));
        let CoreNodeKind::Apply {
            op: apply_op, list, ..
        } = &difference_args[1].kind
        else {
            panic!(
                "expected apply union cutters, got {:?}",
                difference_args[1].kind
            );
        };
        assert!(matches!(
            apply_op,
            CoreOperation::Boolean(CoreBooleanOp::Union)
        ));
        let CoreNodeKind::Map {
            params,
            sources,
            body,
        } = &list.kind
        else {
            panic!("expected mapped cutters, got {:?}", list.kind);
        };
        assert_eq!(params.len(), 1);
        assert!(params[0].contains("cell"), "{}", params[0]);
        assert_eq!(sources.len(), 1);
        assert!(matches!(sources[0].kind, CoreNodeKind::Range { .. }));
        assert_eq!(count_custom_calls(body, "hash-signed"), 2);
        assert_eq!(count_custom_calls(body, "voronoi2"), 1);
    }

    #[test]
    fn compiles_native_voronoi_cell_as_sketch_for_extrude() {
        let program = compile_to_core_program(
            r#"(model
              (part body
                (extrude
                  (voronoi-cell
                    (voronoi-cells 3 3 12 12 1.5 23)
                    4 40 40 1.2)
                  5)))"#,
        )
        .expect("native Voronoi cell profile must compile as a sketch");

        let root = &program.parts[0].root;
        let CoreNodeKind::Call { args, .. } = &root.kind else {
            panic!("expected extrude call");
        };
        assert_eq!(args[0].value_kind, CoreValueKind::Sketch);
        assert!(matches!(
            &args[0].kind,
            CoreNodeKind::Call { op: CoreOperation::Custom(name), args, .. }
                if name == "voronoi-cell" && args.len() == 5
        ));
    }

    #[test]
    fn compiles_native_voronoi_cell_inside_repeat_with_param_derived_bindings() {
        compile_to_core_program(
            r#"(model
              (params (number diameter 90mm))
              (verify (tag preview-exists) (metric preview (manifest has-model-stl)) (expect preview (= true)))
              (part body
                (let* ((radius (/ diameter 2))
                       (sites (voronoi-cells 2 2 10 10 1 7)))
                  (repeat-union cell 4
                    (extrude (voronoi-cell sites cell 30 30 1) radius)))))"#,
        )
        .expect("voronoi-cell in repeat must retain parameter and let bindings");
    }

    #[test]
    fn compiles_chaotic_point_helpers_with_literal_counts_on_expanded_ast_path() {
        let program = compile_to_core_program_from_expanded_ast(
            r#"
            (model
              (part body
                (list
                  (lorenz-points 4 0.01 10)
                  (rossler-points 5 0.05 8)
                  (logistic-bifurcation-points 3 2 4 6)
                  (henon-points 7 9))))
            "#,
        )
        .expect("compile");

        let root = &program.parts[0].root;
        let CoreNodeKind::List(groups) = &root.kind else {
            panic!("expected root list, got {:?}", root.kind);
        };
        assert_eq!(groups.len(), 4);

        let CoreNodeKind::List(lorenz) = &groups[0].kind else {
            panic!("expected lorenz points, got {:?}", groups[0].kind);
        };
        assert_eq!(lorenz.len(), 4);
        assert_eq!(lorenz[0].value_kind, CoreValueKind::Point3);

        let CoreNodeKind::List(rossler) = &groups[1].kind else {
            panic!("expected rossler points, got {:?}", groups[1].kind);
        };
        assert_eq!(rossler.len(), 5);
        assert_eq!(rossler[0].value_kind, CoreValueKind::Point3);

        let CoreNodeKind::List(logistic) = &groups[2].kind else {
            panic!("expected logistic points, got {:?}", groups[2].kind);
        };
        assert_eq!(logistic.len(), 6);
        assert_eq!(logistic[0].value_kind, CoreValueKind::Point2);

        let CoreNodeKind::List(henon) = &groups[3].kind else {
            panic!("expected henon points, got {:?}", groups[3].kind);
        };
        assert_eq!(henon.len(), 7);
        assert_eq!(henon[0].value_kind, CoreValueKind::Point2);
    }

    #[test]
    fn henon_points_compilation_stays_linear_in_point_count() {
        let program = compile_to_core_program_from_expanded_ast(
            r#"
            (model
              (part body
                (path (henon-points 12 9))))
            "#,
        )
        .expect("compile");

        let debug_size = format!("{program:?}").len();
        assert!(
            debug_size < 100_000,
            "henon-points duplicated recurrence AST: {debug_size} debug bytes"
        );
    }

    #[test]
    fn lorenz_points_compilation_stays_linear_in_point_count() {
        let program = compile_to_core_program_from_expanded_ast(
            r#"
            (model
              (part body
                (path (lorenz-points 12 0.01 18))))
            "#,
        )
        .expect("compile");

        let debug_size = format!("{program:?}").len();
        assert!(
            debug_size < 100_000,
            "lorenz-points duplicated recurrence AST: {debug_size} debug bytes"
        );
    }

    #[test]
    fn compiles_chaotic_helpers_into_bounded_geometry_fixtures() {
        let program = compile_to_core_program_from_expanded_ast(
            r#"
            (model
              (part attractor-path
                (path (lorenz-points 9 0.01 18)))
              (part henon-ridge
                (extrude
                  (bspline (henon-points 16 12) :closed #f)
                  2))
              (part chaotic-cloud
                (list
                  (rossler-points 7 0.05 14)
                  (logistic-bifurcation-points 4 3 6 10))))
            "#,
        )
        .expect("compile chaotic geometry fixtures");

        assert_eq!(program.parts.len(), 3);
        let CoreNodeKind::Call {
            op: path_op,
            args: path_args,
            ..
        } = &program.parts[0].root.kind
        else {
            panic!(
                "expected attractor path call, got {:?}",
                program.parts[0].root.kind
            );
        };
        assert!(matches!(path_op, CoreOperation::Path(CorePathOp::Polyline)));
        assert_point_list(&path_args[0], 9, CoreValueKind::Point3, "lorenz path");
        assert_eq!(count_custom_calls(&path_args[0], "clamp"), 27);

        let CoreNodeKind::Call {
            op: ridge_op,
            args: ridge_args,
            ..
        } = &program.parts[1].root.kind
        else {
            panic!(
                "expected henon ridge extrude, got {:?}",
                program.parts[1].root.kind
            );
        };
        assert!(matches!(
            ridge_op,
            CoreOperation::Surface(CoreSurfaceOp::Extrude)
        ));
        let CoreNodeKind::Call {
            op: ridge_profile_op,
            args: ridge_profile_args,
            ..
        } = &ridge_args[0].kind
        else {
            panic!("expected henon bspline, got {:?}", ridge_args[0].kind);
        };
        assert!(matches!(
            ridge_profile_op,
            CoreOperation::Path(CorePathOp::Bspline)
        ));
        assert_point_list(
            &ridge_profile_args[0],
            16,
            CoreValueKind::Point2,
            "henon ridge",
        );
        assert_eq!(count_custom_calls(&ridge_profile_args[0], "clamp"), 32);

        let CoreNodeKind::List(groups) = &program.parts[2].root.kind else {
            panic!(
                "expected chaotic cloud lists, got {:?}",
                program.parts[2].root.kind
            );
        };
        assert_eq!(groups.len(), 2);
        assert_point_list(&groups[0], 7, CoreValueKind::Point3, "rossler cloud");
        assert_point_list(&groups[1], 12, CoreValueKind::Point2, "logistic cloud");
        assert_eq!(count_custom_calls(&groups[0], "clamp"), 21);
        assert_eq!(count_custom_calls(&groups[1], "clamp"), 24);
    }

    #[test]
    fn compiles_native_point_helper_sampler_without_recurrent_tree_explosion() {
        let program = compile_to_core_program(
            r#"
            (model
              (part point_helper_sampler
                (let* ((jittered (jitter2 10 20 2 7))
                       (grid (jittered-grid 3 4 8 8 1.5 7))
                       (polar (polar-points 16 12))
                       (wave (wave-loop 18 12 8 2 3 7))
                       (super-point (superellipse-point (deg->rad 45) 12 8 4))
                       (cells (voronoi-cells 3 4 8 8 1.5 7))
                       (rossler (rossler-points 24 0.03 6))
                       (logistic (logistic-bifurcation-points 8 4 12 10))
                       (x (+ 8 (* 0.01 (+ (length jittered) (length grid) (length polar) (length wave)))))
                       (y (+ 8 (* 0.01 (+ (length super-point) (length cells)))))
                       (z (+ 4 (* 0.01 (+ (length rossler) (length logistic))))))
                  (box x y z))))
            "#,
        )
        .expect("native point helper sampler compiles");

        assert_eq!(program.parts.len(), 1);
        let mut node_ids = Vec::new();
        collect_node_ids(&program.parts[0].root, &mut node_ids);
        assert!(
            node_ids.len() < 5_000,
            "recurrent helpers should compile to a bounded tree, got {} nodes",
            node_ids.len()
        );
    }

    #[test]
    fn compiles_filter_fold_and_reduce_builtins_on_expanded_ast_path() {
        let program = compile_to_core_program_from_expanded_ast(
            r#"
            (model
              (part body
                (list
                  (filter (lambda (i) (< i 3)) (range 0 5))
                  (fold + 0 (range 1 4))
                  (reduce + 0 (range 1 4)))))
            "#,
        )
        .expect("compile");

        let root = &program.parts[0].root;
        let CoreNodeKind::List(groups) = &root.kind else {
            panic!("expected root list, got {:?}", root.kind);
        };
        assert_eq!(groups.len(), 3);

        let CoreNodeKind::List(filtered) = &groups[0].kind else {
            panic!("expected filtered list, got {:?}", groups[0].kind);
        };
        assert_eq!(filtered.len(), 3);
        assert!(matches!(
            filtered[0].kind,
            CoreNodeKind::Literal(crate::ecky_core_ir::CoreLiteral::Number(0.0))
        ));
        assert!(matches!(
            filtered[2].kind,
            CoreNodeKind::Literal(crate::ecky_core_ir::CoreLiteral::Number(2.0))
        ));

        assert_eq!(
            emit_node(&groups[1], &BTreeMap::new(), &BTreeMap::new()),
            "(+ 3 (+ 2 (+ 1 0)))"
        );
        assert_eq!(
            emit_node(&groups[2], &BTreeMap::new(), &BTreeMap::new()),
            "(+ 3 (+ 2 (+ 1 0)))"
        );
    }

    #[test]
    fn reports_sequence_diagnostics_with_op_context() {
        let map_type_err =
            compile_to_core_program_from_expanded_ast("(model (part body (map (lambda (x) x) 1)))")
                .expect_err("map type mismatch");
        assert!(map_type_err.to_string().contains("`map`"));
        assert!(map_type_err.to_string().contains("expected list"));
        assert!(map_type_err.to_string().contains("got number"));

        let map_arity_err = compile_to_core_program_from_expanded_ast(
            "(model (part body (map (lambda (x) x) (range 0 2) (range 0 2))))",
        )
        .expect_err("map arity mismatch");
        assert!(map_arity_err.to_string().contains("`map`"));
        assert!(map_arity_err.to_string().contains("expected arity 2"));
        assert!(map_arity_err.to_string().contains("got arity 1"));

        let filter_type_err = compile_to_core_program_from_expanded_ast(
            "(model (part body (filter (lambda (x) x) (range 0 2))))",
        )
        .expect_err("filter boolean mismatch");
        assert!(filter_type_err.to_string().contains("`filter`"));
        assert!(filter_type_err.to_string().contains("expected boolean"));
        assert!(filter_type_err.to_string().contains("got number"));
    }

    #[test]
    fn compiles_dynamic_tooth_apply_map_on_expanded_ast_path() {
        let program = compile_to_core_program_from_expanded_ast(
            r#"
            (model
              (params
                (number num-teeth 4)
                (number pitch 5)
                (number dz 20)
                (number length 80))
              (part teeth
                (build
                  (shape tooth
                    (box 2 4 1))
                  (shape num-teeth
                    (max 0 (floor (/ length pitch))))
                  (result
                    (apply union
                      (map
                        (lambda (i)
                          (let* ((x (* (+ i 0.5) pitch))
                                 (slope (* (/ dz length)
                                           (sin (* pi (/ x length)))))
                                 (angle-deg (rad (atan slope)))
                                 (angle2-deg (rad (atan2 dz length))))
                            (translate x 0 0
                              (rotate 0 (+ angle-deg angle2-deg) 0 tooth))))
                        (range 0 num-teeth)))))))
            "#,
        )
        .expect("compile dynamic tooth math");

        let param_names = program
            .parameters
            .iter()
            .map(|param| (param.id.raw(), param.key.clone()))
            .collect::<BTreeMap<_, _>>();
        let rendered = emit_node(&program.parts[0].root, &param_names, &BTreeMap::new());
        assert!(rendered.contains("(apply union"), "{rendered}");
        assert!(rendered.contains("(map (lambda ("), "{rendered}");
        assert!(rendered.contains("(range 0 num-teeth)"), "{rendered}");
        assert!(rendered.contains("(floor (/ length pitch))"), "{rendered}");
        assert!(rendered.contains("(atan "), "{rendered}");
        assert!(rendered.contains("(atan2 dz length)"), "{rendered}");
    }

    #[test]
    fn compiles_align_and_plane_location_on_expanded_ast_path() {
        let program = compile_to_core_program_from_expanded_ast(
            r#"
            (model
              (part body
                (build
                  (shape base-plane
                    (plane :origin '(1 2 3) :x '(1 0 0) :normal '(0 0 1)))
                  (shape peg
                    (box 4 6 8 :align '(min center max)))
                  (result
                    (place
                      (location base-plane :offset '(5 0 0) :rotate '(0 90 0))
                      peg)))))
            "#,
        )
        .expect("compile");

        let root = &program.parts[0].root;
        let CoreNodeKind::Build { bindings, result } = &root.kind else {
            panic!("expected build, got {:?}", root.kind);
        };
        assert_eq!(bindings.len(), 2);
        let CoreNodeKind::Call { op, keywords, .. } = &bindings[0].value.kind else {
            panic!("expected plane call, got {:?}", bindings[0].value.kind);
        };
        assert!(matches!(op, CoreOperation::Frame(CoreFrameOp::Plane)));
        assert_eq!(keywords.len(), 3);

        let CoreNodeKind::Call { op, keywords, .. } = &bindings[1].value.kind else {
            panic!("expected box call, got {:?}", bindings[1].value.kind);
        };
        assert!(matches!(op, CoreOperation::Primitive(CorePrimitive::Box)));
        assert_eq!(keywords.len(), 1);

        let rendered = emit_node(root, &BTreeMap::new(), &BTreeMap::new());
        assert!(rendered.contains("(plane :origin (1 2 3) :x (1 0 0) :normal (0 0 1))"));
        assert!(rendered.contains("(box 4 6 8 :align (min center max))"));
        assert!(rendered.contains("(location base-plane :offset (5 0 0) :rotate (0 90 0))"));

        let CoreNodeKind::Call { op, .. } = &result.kind else {
            panic!("expected place call, got {:?}", result.kind);
        };
        assert!(matches!(op, CoreOperation::Frame(CoreFrameOp::Place)));
    }

    #[test]
    fn compiles_typed_hole_placeholder_in_expression_position() {
        let program = compile_to_core_program(
            r#"
            (model
              (part body
                (difference
                  (hole :type Solid :goal "snap clip outer body")
                  (box 1 1 1))))
            "#,
        )
        .expect("compile typed hole");

        let CoreNodeKind::Call { op, args, .. } = &program.parts[0].root.kind else {
            panic!("expected difference call");
        };
        assert!(matches!(
            op,
            CoreOperation::Boolean(CoreBooleanOp::Difference)
        ));
        assert_eq!(args[0].value_kind, CoreValueKind::Solid);
        let CoreNodeKind::Call {
            op: hole_op,
            keywords,
            ..
        } = &args[0].kind
        else {
            panic!("expected hole call");
        };
        assert!(matches!(hole_op, CoreOperation::Custom(name) if name == "hole"));
        assert_eq!(keywords.len(), 2);
    }

    #[test]
    fn compiles_helical_ridge_as_custom_surface_with_args_and_keywords() {
        let program = compile_to_core_program(
            r#"
            (model
              (part thread
                (helical-ridge
                  :radius 18
                  :pitch 3
                  :height 24
                  :base-width 1.2
                  :crest-width 0.35
                  :depth 0.6
                  :female #t
                  :clearance 0.15
                  :lefthand #t)))
            "#,
        )
        .expect("compile helical ridge");

        let root = &program.parts[0].root;
        let CoreNodeKind::Call { op, args, keywords } = &root.kind else {
            panic!("expected helical-ridge call, got {:?}", root.kind);
        };

        assert!(matches!(op, CoreOperation::Custom(name) if name == "helical-ridge"));
        assert_eq!(root.value_kind, CoreValueKind::Solid);
        assert!(
            root.span.is_some(),
            "helical-ridge call should keep source span"
        );
        assert!(args.is_empty());

        let names = keywords
            .iter()
            .map(|keyword| keyword.name.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            names,
            vec![
                "radius",
                "pitch",
                "height",
                "base-width",
                "crest-width",
                "depth",
                "female",
                "clearance",
                "lefthand"
            ]
        );

        let numeric_values = keywords
            .iter()
            .filter_map(|keyword| match &keyword.source_node().kind {
                CoreNodeKind::Literal(CoreLiteral::Number(value)) => Some(*value),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(numeric_values, vec![18.0, 3.0, 24.0, 1.2, 0.35, 0.6, 0.15]);
        assert_eq!(
            emit_node(root, &BTreeMap::new(), &BTreeMap::new()),
            "(helical-ridge :radius 18 :pitch 3 :height 24 :base-width 1.2 :crest-width 0.35 :depth 0.6 :female #t :clearance 0.15 :lefthand #t)"
        );
        assert!(
            keywords
                .iter()
                .all(|keyword| keyword.source_node().span.is_some()),
            "keyword value nodes should keep source spans"
        );
    }

    #[test]
    fn compiles_exact_edge_selector_keyword_payload() {
        let program = compile_to_core_program(
            r#"
            (model
              (part body
                (fillet 0.5
                  :edges "target-id:body:edge:0:0-0-0_0-0-10"
                  (box 10 10 10))))
            "#,
        )
        .expect("compile");
        // Single-expression parts may compile to a bare call (no `build`
        // wrapper); accept both shapes.
        let result = match &program.parts[0].root.kind {
            CoreNodeKind::Build { result, .. } => result.as_ref(),
            _ => &program.parts[0].root,
        };
        let CoreNodeKind::Call { keywords, .. } = &result.kind else {
            panic!("expected call, got {:?}", result.kind);
        };
        assert_eq!(keywords.len(), 1);
        assert_eq!(
            keywords[0].selector_payload(),
            Some(CoreSelectorPayload::EdgeTargetIds(vec![
                "body:edge:0:0-0-0_0-0-10".into()
            ]))
            .as_ref()
        );
    }

    #[test]
    fn compiles_coarse_edge_selector_keyword_payload() {
        let program = compile_to_core_program(
            r#"
            (model
              (part body
                (fillet 0.5
                  :edges "left+vertical"
                  (box 10 10 10))))
            "#,
        )
        .expect("compile");
        // Single-expression parts may compile to a bare call; accept both.
        let result = match &program.parts[0].root.kind {
            CoreNodeKind::Build { result, .. } => result.as_ref(),
            _ => &program.parts[0].root,
        };
        let CoreNodeKind::Call { keywords, .. } = &result.kind else {
            panic!("expected call, got {:?}", result.kind);
        };
        assert_eq!(
            keywords[0].selector_payload(),
            Some(CoreSelectorPayload::EdgeClauses(vec![
                crate::ecky_core_ir::CoreEdgeSelectorClause::Boundary {
                    axis: crate::ecky_core_ir::CoreEdgeAxis::X,
                    bound: crate::ecky_core_ir::CoreEdgeBound::Min,
                },
                crate::ecky_core_ir::CoreEdgeSelectorClause::Axis(
                    crate::ecky_core_ir::CoreEdgeAxis::Z,
                ),
            ]))
            .as_ref()
        );
    }

    #[test]
    fn compiles_created_by_selector_keyword_on_expanded_path() {
        let program = compile_to_core_program(
            r#"
            (model
              (part body
                (build
                  (shape blank (box 10 10 10))
                  (shape pocket (box 4 4 4))
                  (shape solid (difference blank pocket))
                  (result
                    (fillet 0.5
                      :edges "left+vertical"
                      :created-by pocket
                      solid)))))
            "#,
        )
        .expect("compile");
        let CoreNodeKind::Build { result, .. } = &program.parts[0].root.kind else {
            panic!("expected build");
        };
        let CoreNodeKind::Call { keywords, .. } = &result.kind else {
            panic!("expected call");
        };
        assert_eq!(keywords.len(), 2);
        assert_eq!(keywords[0].name, "edges");
        assert_eq!(keywords[1].name, "created-by");
        assert_eq!(
            keywords[0].selector_payload(),
            Some(CoreSelectorPayload::EdgeClauses(vec![
                crate::ecky_core_ir::CoreEdgeSelectorClause::Boundary {
                    axis: crate::ecky_core_ir::CoreEdgeAxis::X,
                    bound: crate::ecky_core_ir::CoreEdgeBound::Min,
                },
                crate::ecky_core_ir::CoreEdgeSelectorClause::Axis(
                    crate::ecky_core_ir::CoreEdgeAxis::Z,
                ),
            ]))
            .as_ref()
        );
        assert_eq!(keywords[1].selector_payload(), None);
        assert!(
            matches!(
                &keywords[1].source_node().kind,
                CoreNodeKind::Reference(CoreReference::Local(name)) if name == "pocket"
            ) || matches!(
                &keywords[1].source_node().kind,
                CoreNodeKind::Reference(CoreReference::Node(_))
            )
        );
    }

    #[test]
    fn compiles_exact_face_selector_keyword_payload() {
        let program = compile_to_core_program(
            r#"
            (model
              (part body
                (shell 0.8
                  :faces "target-id:body:face:0:0-0-10:400"
                  (box 10 10 10))))
            "#,
        )
        .expect("compile");
        // Single-expression parts may compile to a bare call; accept both.
        let result = match &program.parts[0].root.kind {
            CoreNodeKind::Build { result, .. } => result.as_ref(),
            _ => &program.parts[0].root,
        };
        let CoreNodeKind::Call { keywords, .. } = &result.kind else {
            panic!("expected call, got {:?}", result.kind);
        };
        assert_eq!(keywords.len(), 1);
        assert_eq!(
            keywords[0].selector_payload(),
            Some(CoreSelectorPayload::FaceTargetIds(vec![
                "body:face:0:0-0-10:400".into()
            ]))
            .as_ref()
        );
    }

    #[test]
    fn compiles_coarse_face_selector_keyword_payload() {
        let program = compile_to_core_program(
            r#"
            (model
              (part body
                (shell 0.8
                  :faces "top"
                  (box 10 10 10))))
            "#,
        )
        .expect("compile");
        let CoreNodeKind::Call { keywords, .. } = &program.parts[0].root.kind else {
            panic!("expected call");
        };
        assert_eq!(keywords.len(), 1);
        assert_eq!(
            keywords[0].selector_payload(),
            Some(CoreSelectorPayload::FaceClauses(vec![
                crate::ecky_core_ir::CoreFaceSelectorClause::Boundary {
                    axis: crate::ecky_core_ir::CoreEdgeAxis::Z,
                    bound: crate::ecky_core_ir::CoreEdgeBound::Max,
                },
            ]))
            .as_ref()
        );
    }

    #[test]
    fn compiles_richer_face_selector_keyword_payload() {
        let program = compile_to_core_program(
            r#"
            (model
              (part body
                (shell 0.8
                  :faces "planar+normal-z+area-max"
                  (box 10 10 10))))
            "#,
        )
        .expect("compile");
        let CoreNodeKind::Call { keywords, .. } = &program.parts[0].root.kind else {
            panic!("expected call");
        };
        assert_eq!(keywords.len(), 1);
        assert_eq!(
            keywords[0].selector_payload(),
            Some(CoreSelectorPayload::FaceClauses(vec![
                crate::ecky_core_ir::CoreFaceSelectorClause::Planar,
                crate::ecky_core_ir::CoreFaceSelectorClause::Normal(
                    crate::ecky_core_ir::CoreEdgeAxis::Z,
                ),
                crate::ecky_core_ir::CoreFaceSelectorClause::Area(
                    crate::ecky_core_ir::CoreFaceAreaRank::Max,
                ),
            ]))
            .as_ref()
        );
    }

    #[test]
    fn compiles_authored_face_tag_selector_payload() {
        let program = compile_to_core_program(
            r#"
            (model
              (tag-face mounting_top :faces "top" body)
              (part body
                (shell 0.8
                  :faces (tag mounting_top)
                  (box 10 10 10))))
            "#,
        )
        .expect("compile");

        assert_eq!(program.selector_tags.len(), 1);
        assert_eq!(program.selector_tags[0].name, "mounting_top");
        assert_eq!(program.selector_tags[0].authored_selector, "top");
        assert_eq!(program.selector_tags[0].target, "body");
        let CoreNodeKind::Call { keywords, .. } = &program.parts[0].root.kind else {
            panic!("expected call");
        };
        assert_eq!(
            keywords[0].selector_payload(),
            Some(CoreSelectorPayload::FaceTargetIds(vec![
                "tag:mounting_top".into()
            ]))
            .as_ref()
        );
    }

    #[test]
    fn compiles_exact_vertex_tag_for_capture_validation() {
        let program = compile_to_core_program(
            r#"
            (model
              (tag-vertex datum_origin :vertex "target-id:body:vertex:0:0-0-0" body)
              (part body (box 10 10 10)))
            "#,
        )
        .expect("compile vertex tag");

        assert_eq!(program.selector_tags.len(), 1);
        assert_eq!(program.selector_tags[0].name, "datum_origin");
        assert_eq!(program.selector_tags[0].kind, CoreSelectorTagKind::Vertex);
        assert_eq!(
            program.selector_tags[0].authored_selector,
            "target-id:body:vertex:0:0-0-0"
        );
    }

    #[test]
    fn runtime_path_compiles_authored_face_tag_selector_payload() {
        let program = compile_to_core_program_via_runtime(
            r#"
            (model
              (tag-face mounting_top :faces "top" body)
              (part body
                (shell 0.8
                  :faces (tag mounting_top)
                  (box 10 10 10))))
            "#,
        )
        .expect("runtime compile");

        assert_eq!(program.selector_tags.len(), 1);
        assert_eq!(program.selector_tags[0].name, "mounting_top");
        let CoreNodeKind::Call { keywords, .. } = &program.parts[0].root.kind else {
            panic!("expected call");
        };
        assert_eq!(
            keywords[0].selector_payload(),
            Some(CoreSelectorPayload::FaceTargetIds(vec![
                "tag:mounting_top".into()
            ]))
            .as_ref()
        );
    }

    #[test]
    fn runtime_path_compiles_created_by_selector_keyword() {
        let program = compile_to_core_program_via_runtime(
            r#"
            (model
              (part body
                (build
                  (shape blank (box 10 10 10))
                  (shape pocket (box 4 4 4))
                  (shape solid (difference blank pocket))
                  (result
                    (fillet 0.5
                      :edges "left+vertical"
                      :created-by pocket
                      solid)))))
            "#,
        )
        .expect("runtime compile");
        let CoreNodeKind::Build { result, .. } = &program.parts[0].root.kind else {
            panic!("expected build");
        };
        let CoreNodeKind::Call { keywords, .. } = &result.kind else {
            panic!("expected call");
        };
        assert_eq!(keywords.len(), 2);
        assert_eq!(keywords[1].name, "created-by");
        assert_eq!(keywords[1].selector_payload(), None);
        assert!(
            matches!(
                &keywords[1].source_node().kind,
                CoreNodeKind::Reference(CoreReference::Local(name)) if name == "pocket"
            ) || matches!(
                &keywords[1].source_node().kind,
                CoreNodeKind::Reference(CoreReference::Node(_))
            )
        );
    }

    #[test]
    fn clone_node_with_fresh_ids_preserves_selector_payload() {
        let program = compile_to_core_program(
            r#"
            (model
              (part body
                (fillet 0.5
                  :edges "target-id:body:edge:0:0-0-0_0-0-10"
                  (box 10 10 10))))
            "#,
        )
        .expect("compile");
        let mut next_node = 10_000;
        let cloned = clone_node_with_fresh_ids(&program.parts[0].root, &mut next_node);
        let CoreNodeKind::Call { keywords, .. } = &cloned.kind else {
            panic!("expected call");
        };
        assert_eq!(
            keywords[0].selector_payload(),
            Some(CoreSelectorPayload::EdgeTargetIds(vec![
                "body:edge:0:0-0-0_0-0-10".into()
            ]))
            .as_ref()
        );
    }

    #[test]
    fn typed_hole_type_mismatch_fails_typecheck() {
        let err = compile_to_core_program(
            r#"
            (model
              (part body
                (extrude (hole :type solid :goal "wrong profile") 5)))
            "#,
        )
        .expect_err("solid hole cannot be extruded as sketch");

        let message = err.to_string();
        assert!(message.contains("extrude"), "{message}");
        assert!(message.contains("sketch"), "{message}");
        assert!(message.contains("solid"), "{message}");
    }

    #[test]
    fn component_clause_roles_cover_model_part_feature() {
        // T1 representation: model -> Root, part/feature -> Output, define-component -> Library (T2).
        let root = ComponentClause {
            role: ComponentRole::Root,
            spelling: "model".to_string(),
        };
        let part = ComponentClause {
            role: ComponentRole::Output,
            spelling: "part".to_string(),
        };
        let feature = ComponentClause {
            role: ComponentRole::Output,
            spelling: "feature".to_string(),
        };
        assert_eq!(root.role, ComponentRole::Root);
        assert_eq!(part.role, ComponentRole::Output);
        assert_eq!(feature.role, ComponentRole::Output);
        assert_ne!(ComponentRole::Library, ComponentRole::Output);
    }

    #[test]
    fn component_emit_preserves_part_spelling() {
        let source = "(model (part my_part (box 1 1 1)))";
        let program = compile_to_core_program(source).expect("compile");
        let emitted = emit_program(&program);

        assert!(
            emitted.contains("(part my_part"),
            "emitted should preserve 'part' spelling: {emitted}"
        );
        assert!(
            !emitted.contains("(feature my_part"),
            "should not emit as feature"
        );
    }

    #[test]
    fn component_emit_preserves_feature_spelling() {
        let source = r#"
            (model
              (part body (box 1 1 1))
              (feature my_feature :role "chamfer" (box 1 1 1)))
        "#;
        let program = compile_to_core_program(source).expect("compile");
        let emitted = emit_program(&program);

        assert!(
            emitted.contains("(feature my_feature"),
            "emitted should preserve 'feature' spelling: {emitted}"
        );
    }

    #[test]
    fn component_roundtrip_preserves_spellings() {
        let source = r#"
            (model
              (part shell (box 2 2 2))
              (part core (box 1 1 1))
              (feature trim :role "finish" (box 1 1 1)))
        "#;
        let program = compile_to_core_program(source).expect("compile");
        let emitted = emit_program(&program);
        let program2 = compile_to_core_program(&emitted).expect("recompile");

        // Core structure must be identical
        assert_eq!(
            program.parts.len(),
            program2.parts.len(),
            "part count must match"
        );
        assert_eq!(
            program.parts[0].key, program2.parts[0].key,
            "part 0 key must match"
        );
        assert_eq!(
            program.parts[1].key, program2.parts[1].key,
            "part 1 key must match"
        );
        assert_eq!(
            program.parts[2].key, program2.parts[2].key,
            "part 2 key must match"
        );

        // Emitted source must preserve spellings
        let emitted2 = emit_program(&program2);
        assert!(
            emitted.contains("(part shell"),
            "first emit should have 'part shell'"
        );
        assert!(
            emitted2.contains("(part shell"),
            "second emit should preserve 'part shell'"
        );
        assert!(
            emitted.contains("(feature trim"),
            "first emit should have 'feature trim'"
        );
        assert!(
            emitted2.contains("(feature trim"),
            "second emit should preserve 'feature trim'"
        );
    }

    // --- T2: define-component and instantiation ---

    fn component_let_bindings(node: &CoreNode) -> &[CoreBinding] {
        let CoreNodeKind::Let { bindings, .. } = &node.kind else {
            panic!("expected component expansion let, got {:?}", node.kind);
        };
        bindings
    }

    fn binding_number(bindings: &[CoreBinding], name: &str) -> f64 {
        let demangle = |raw: &str| -> String {
            let raw = normalize_hygienic_op_name(raw);
            raw.trim_start_matches('#')
                .trim_end_matches(|c: char| c.is_ascii_digit())
                .to_string()
        };
        let binding = bindings
            .iter()
            .find(|binding| demangle(&binding.name) == name)
            .unwrap_or_else(|| panic!("missing binding `{name}` in {bindings:?}"));
        match &binding.value.kind {
            CoreNodeKind::Literal(crate::ecky_core_ir::CoreLiteral::Number(value)) => *value,
            other => panic!("binding `{name}` is not a number literal: {other:?}"),
        }
    }

    fn collect_node_ids(node: &CoreNode, seen: &mut Vec<u64>) {
        seen.push(node.id.raw());
        match &node.kind {
            CoreNodeKind::Call { args, .. } => {
                for arg in args {
                    collect_node_ids(arg, seen);
                }
            }
            CoreNodeKind::Let { bindings, body } => {
                for binding in bindings {
                    collect_node_ids(&binding.value, seen);
                }
                collect_node_ids(body, seen);
            }
            CoreNodeKind::List(items) | CoreNodeKind::Group(items) => {
                for item in items {
                    collect_node_ids(item, seen);
                }
            }
            CoreNodeKind::If {
                condition,
                then_branch,
                else_branch,
            } => {
                collect_node_ids(condition, seen);
                collect_node_ids(then_branch, seen);
                collect_node_ids(else_branch, seen);
            }
            _ => {}
        }
    }

    #[test]
    fn define_component_instantiation_applies_defaults_and_overrides() {
        let program = compile_to_core_program(
            r#"
            (define-component knuckle
              ((number pin_d 8) (number clearance 0.3))
              (difference
                (cylinder (* 2 pin_d) 10)
                (cylinder (+ pin_d clearance) 12)))
            (model
              (part hinge_a (knuckle :pin_d 6))
              (part hinge_b (knuckle)))
            "#,
        )
        .expect("compile");

        assert_eq!(program.parts.len(), 2);
        assert_eq!(program.parts[0].key, "hinge_a");
        assert_eq!(program.parts[1].key, "hinge_b");

        let a_bindings = component_let_bindings(&program.parts[0].root);
        assert_eq!(binding_number(a_bindings, "pin_d"), 6.0);
        assert_eq!(binding_number(a_bindings, "clearance"), 0.3);

        let b_bindings = component_let_bindings(&program.parts[1].root);
        assert_eq!(binding_number(b_bindings, "pin_d"), 8.0);
        assert_eq!(binding_number(b_bindings, "clearance"), 0.3);
    }

    #[test]
    fn define_component_inside_model_is_supported() {
        let program = compile_to_core_program(
            r#"
            (model
              (define-component stub ((number size 4)) (box size size size))
              (part body (stub :size 2)))
            "#,
        )
        .expect("compile");

        assert_eq!(program.parts.len(), 1);
        let bindings = component_let_bindings(&program.parts[0].root);
        assert_eq!(binding_number(bindings, "size"), 2.0);
    }

    #[test]
    fn local_component_port_moves_between_front_and_side_by_target_reference_only() {
        let source = r#"
            (define-component c-latch
              ((number length 20))
              (ports
                (port mount
                  :type "mechanical.latch.mount.v1"
                  :frame (frame
                    :origin '(0 0 0)
                    :x-axis '(1 0 0)
                    :z-axis '(0 0 1))))
              (box length 4 2))
            (model
              (part enclosure
                (ports
                  (port front-left-latch
                    :type "mechanical.latch.mount.v1"
                    :frame (frame
                      :origin '(0 -25 15)
                      :x-axis '(1 0 0)
                      :z-axis '(0 -1 0)))
                  (port side-left-latch
                    :type "mechanical.latch.mount.v1"
                    :frame (frame
                      :origin '(50 0 15)
                      :x-axis '(0 1 0)
                      :z-axis '(1 0 0))))
                (box 100 50 30 :align '(center center min)))
              (part front-latch
                (place-component
                  (c-latch)
                  :from mount
                  :to (port-ref enclosure front-left-latch)
                  :normal opposed))
              (part side-latch
                (place-component
                  (c-latch)
                  :from mount
                  :to (port-ref enclosure side-left-latch)
                  :normal opposed)))
        "#;

        let program = compile_to_core_program(source).expect("local ports and mates compile");
        assert_eq!(program.parts.len(), 3);
        assert_eq!(program.parts[1].key, "front-latch");
        assert_eq!(program.parts[2].key, "side-latch");

        fn contains_place(node: &CoreNode) -> bool {
            matches!(
                &node.kind,
                CoreNodeKind::Call {
                    op: CoreOperation::Frame(CoreFrameOp::Place),
                    ..
                }
            ) || node_children(node).into_iter().any(contains_place)
        }

        assert!(contains_place(&program.parts[1].root));
        assert!(contains_place(&program.parts[2].root));
    }

    #[test]
    fn component_placement_evidence_explains_orthogonal_target_without_mesh_math() {
        let source = r#"
            (define-component latch ((number clearance 0.3))
              (ports (port mount :type "mount.v1" :params ((clearance clearance))
                :frame (frame :origin '(0 0 0) :x-axis '(1 0 0) :z-axis '(0 0 1))))
              (box 20 4 2))
            (model
              (part enclosure
                (ports (port side :type "mount.v1"
                  :frame (frame :origin '(50 0 15) :x-axis '(0 1 0) :z-axis '(1 0 0))))
                (box 100 50 30))
              (part side-latch
                (place-component (latch :clearance 0.4) :from mount
                  :to (port-ref enclosure side) :normal opposed :mirror x)))
        "#;

        let evidence = inspect_component_placement_evidence(source, &BTreeMap::new())
            .expect("placement evidence");
        assert_eq!(evidence.len(), 1);
        let placement = &evidence[0];
        assert_eq!(placement.instance_id, "side-latch");
        assert_eq!(placement.component_id, "latch");
        assert_eq!(placement.source_port_id, "mount");
        assert_eq!(placement.target_instance_id, "enclosure");
        assert_eq!(placement.target_port_id, "side");
        assert_eq!(placement.mirror_axis, Some(MirrorAxis::X));
        assert_eq!(placement.resolved_fit_values.get("clearance"), Some(&0.4));
        assert_eq!(placement.placement_frame.z_axis, [-1.0, 0.0, 0.0]);
        assert!(placement.source_start.is_some());
        assert!(placement.source_end.is_some());
    }

    #[test]
    fn component_interface_emitter_preserves_mate_intent_and_order() {
        let source = r#"
            (define-component latch ()
              (ports (port mount :type "mount.v1"
                :frame (frame :origin '(0 0 0) :x-axis '(1 0 0) :z-axis '(0 0 1))))
              (box 1 1 1))
            (model
              (part body
                (ports (port target :type "mount.v1"
                  :frame (frame :origin '(10 0 0) :x-axis '(1 0 0) :z-axis '(0 0 1))))
                (box 2 2 2))
              (part latch-instance
                (place-component (latch) :from mount :to (port-ref body target)
                  :normal opposed :roll 10 :offset '(0 0 0.2) :mirror y)))
        "#;

        let emitted = emit_component_interface_source(source).expect("authoring emit");
        assert!(emitted.contains("place-component"), "{emitted}");
        assert!(emitted.contains("port-ref body target"), "{emitted}");
        assert!(emitted.contains(":normal opposed"), "{emitted}");
        assert!(emitted.contains(":roll 10"), "{emitted}");
        assert!(emitted.contains(":mirror y"), "{emitted}");
        assert!(!emitted.contains("(place (plane"), "{emitted}");

        let mut before = inspect_component_placement_evidence(source, &BTreeMap::new())
            .expect("before evidence");
        let mut after = inspect_component_placement_evidence(&emitted, &BTreeMap::new())
            .expect("after evidence");
        for placement in before.iter_mut().chain(after.iter_mut()) {
            placement.source_start = None;
            placement.source_end = None;
        }
        assert_eq!(before, after);
    }

    #[test]
    fn component_placement_lowering_is_byte_identical_for_legacy_source() {
        let source = "(model\n  (part body (translate 1 2 3 (box 10 20 30))))\n";
        assert_eq!(
            lower_component_placement_source(source).expect("legacy pass-through"),
            source
        );

        let before = compile_to_core_program(source).expect("legacy compile");
        let after_source = lower_component_placement_source(source).expect("lowering");
        let after = compile_to_core_program(&after_source).expect("lowered compile");
        assert_eq!(
            before
                .parts
                .iter()
                .map(|part| &part.key)
                .collect::<Vec<_>>(),
            after.parts.iter().map(|part| &part.key).collect::<Vec<_>>()
        );
        assert_eq!(emit_program(&before), emit_program(&after));
    }

    #[test]
    fn component_port_rejects_invalid_axes_with_owner_port_and_span() {
        let error = compile_to_core_program(
            r#"
            (define-component latch ()
              (ports
                (port mount :type "mount.v1"
                  :frame (frame :origin '(0 0 0) :x-axis '(0 0 2) :z-axis '(0 0 1))))
              (box 1 1 1))
            (model (part body (latch)))
            "#,
        )
        .expect_err("parallel axes fail");
        assert!(error.message.contains("latch"), "{error}");
        assert!(error.message.contains("mount"), "{error}");
        assert!(error.message.contains("xAxis"), "{error}");
        assert!(error.message.contains("zAxis"), "{error}");
        assert!(
            error.primary_span.is_some(),
            "missing source span: {error:?}"
        );
    }

    #[test]
    fn component_mate_rejects_missing_target_port_and_incompatible_type() {
        let source = |target_port: &str, target_type: &str| {
            format!(
                r#"
                (define-component latch ()
                  (ports (port mount :type "mount.v1"
                    :frame (frame :origin '(0 0 0) :x-axis '(1 0 0) :z-axis '(0 0 1))))
                  (box 1 1 1))
                (model
                  (part body
                    (ports (port target :type "{target_type}"
                      :frame (frame :origin '(0 0 0) :x-axis '(1 0 0) :z-axis '(0 0 1))))
                    (box 2 2 2))
                  (part latch-instance
                    (place-component (latch)
                      :from mount :to (port-ref body {target_port}) :normal aligned)))
                "#
            )
        };

        let missing = compile_to_core_program(&source("absent", "mount.v1"))
            .expect_err("missing target fails");
        assert!(missing.message.contains("body.absent"), "{missing}");
        assert!(missing.message.contains("latch-instance"), "{missing}");
        assert!(missing.message.contains("sourceFrame="), "{missing}");
        assert!(missing.message.contains("sourceFit="), "{missing}");
        assert!(missing.primary_span.is_some(), "{missing:?}");

        let incompatible = compile_to_core_program(&source("target", "other.v1"))
            .expect_err("incompatible type fails");
        assert!(incompatible.message.contains("mount.v1"), "{incompatible}");
        assert!(incompatible.message.contains("other.v1"), "{incompatible}");
        assert!(
            incompatible.message.contains("latch-instance"),
            "{incompatible}"
        );
        assert!(
            incompatible.message.contains("sourceFrame="),
            "{incompatible}"
        );
        assert!(
            incompatible.message.contains("targetFrame="),
            "{incompatible}"
        );
        assert!(
            incompatible.message.contains("sourceFit="),
            "{incompatible}"
        );
        assert!(
            incompatible.message.contains("targetFit="),
            "{incompatible}"
        );
        assert!(incompatible.primary_span.is_some(), "{incompatible:?}");
    }

    #[test]
    fn component_mate_requires_explicit_normal_mode() {
        let error = compile_to_core_program(
            r#"
            (define-component latch ()
              (ports (port mount :type "mount.v1"
                :frame (frame :origin '(0 0 0) :x-axis '(1 0 0) :z-axis '(0 0 1))))
              (box 1 1 1))
            (model
              (part body
                (ports (port target :type "mount.v1"
                  :frame (frame :origin '(0 0 0) :x-axis '(1 0 0) :z-axis '(0 0 1))))
                (box 2 2 2))
              (part latch-instance
                (place-component (latch) :from mount :to (port-ref body target))))
            "#,
        )
        .expect_err("normal mode required");
        assert!(error.message.contains("explicit `:normal"), "{error}");
    }

    #[test]
    fn component_interface_rejects_duplicate_dynamic_nonfinite_and_anonymous_fit_inputs() {
        let duplicate = compile_to_core_program(
            r#"
            (define-component latch () (box 1 1 1))
            (define-component latch () (box 2 2 2))
            (model (part body (latch)))
            "#,
        )
        .expect_err("duplicate component id rejected");
        assert!(
            duplicate.message.contains("defined more than once"),
            "{duplicate}"
        );

        let dynamic_port = compile_to_core_program(
            r#"
            (define-component latch ()
              (ports (port (if true mount other) :type "mount.v1"
                :frame (frame :origin '(0 0 0) :x-axis '(1 0 0) :z-axis '(0 0 1))))
              (box 1 1 1))
            (model (part body (latch)))
            "#,
        )
        .expect_err("dynamic port id rejected");
        assert!(
            dynamic_port.message.contains("literal symbol"),
            "{dynamic_port}"
        );

        let dynamic_type = compile_to_core_program(
            r#"
            (define-component latch ()
              (ports (port mount :type (if true "mount.v1" "other.v1")
                :frame (frame :origin '(0 0 0) :x-axis '(1 0 0) :z-axis '(0 0 1))))
              (box 1 1 1))
            (model (part body (latch)))
            "#,
        )
        .expect_err("dynamic type rejected");
        assert!(
            dynamic_type.message.contains("symbol or text"),
            "{dynamic_type}"
        );

        let nonfinite = compile_to_core_program(
            r#"
            (define-component latch ()
              (ports (port mount :type "mount.v1"
                :frame (frame :origin '(0 0 0)
                  :x-axis (list (/ 1 0) 0 0) :z-axis '(0 0 1))))
              (box 1 1 1))
            (model
              (part body
                (ports (port target :type "mount.v1" :frame
                  (frame :origin '(0 0 0) :x-axis '(1 0 0) :z-axis '(0 0 1))))
                (box 2 2 2))
              (part latch-instance (place-component (latch) :from mount
                :to (port-ref body target) :normal aligned)))
            "#,
        )
        .expect_err("non-finite axis rejected");
        assert!(nonfinite.message.contains("non-finite"), "{nonfinite}");

        let anonymous = compile_to_core_program(
            r#"
            (define-component latch ((number clearance 0.3))
              (ports (port mount :type "mount.v1" :params ((clearance clearance))
                :frame (frame :origin '(0 0 0) :x-axis '(1 0 0) :z-axis '(0 0 1))))
              (box 1 1 1))
            (model
              (part body
                (ports (port target :type "mount.v1" :frame
                  (frame :origin '(0 0 0) :x-axis '(1 0 0) :z-axis '(0 0 1))))
                (box 2 2 2))
              (part latch-instance (place-component (latch) :from mount
                :to (port-ref body target) :normal aligned :offset '(0 0 0.3))))
            "#,
        )
        .expect_err("anonymous fit offset rejected");
        assert!(
            anonymous.message.contains("anonymous non-zero offset"),
            "{anonymous}"
        );

        compile_to_core_program(
            r#"
            (define-component latch ((number clearance 0.3))
              (ports (port mount :type "mount.v1" :params ((clearance clearance))
                :frame (frame :origin '(0 0 0) :x-axis '(1 0 0) :z-axis '(0 0 1))))
              (box 1 1 1))
            (model
              (params (number clearance 0.3))
              (part body
                (ports (port target :type "mount.v1" :frame
                  (frame :origin '(0 0 0) :x-axis '(1 0 0) :z-axis '(0 0 1))))
                (box 2 2 2))
              (part latch-instance (place-component (latch :clearance clearance) :from mount
                :to (port-ref body target) :normal aligned
                :offset (list 0 0 clearance))))
            "#,
        )
        .expect("named fit offset compiles");
    }

    #[test]
    fn component_port_accepts_named_metadata_and_declared_compatibility() {
        let program = compile_to_core_program(
            r#"
            (define-component latch ((number clearance 0.3))
              (ports
                (port mount
                  :type "latch.mount.v1"
                  :compatible-with '(wall.mount.v1)
                  :params ((clearance clearance))
                  :frame (frame :origin '(0 0 0) :x-axis '(1 0 0) :z-axis '(0 0 1))))
              (box 1 1 1))
            (model
              (part body
                (ports (port target :type "wall.mount.v1"
                  :frame (frame :origin '(0 0 0) :x-axis '(1 0 0) :z-axis '(0 0 1))))
                (box 2 2 2))
              (part latch-instance
                (place-component (latch :clearance 0.4)
                  :from mount :to (port-ref body target) :normal aligned)))
            "#,
        )
        .expect("named metadata and compatibility compile");
        assert_eq!(program.parts.len(), 2);
    }

    #[test]
    fn component_mate_accepts_roll_offset_and_local_mirror() {
        let program = compile_to_core_program(
            r#"
            (define-component latch ()
              (ports (port mount :type "mount.v1"
                :frame (frame :origin '(0 0 0) :x-axis '(1 0 0) :z-axis '(0 0 1))))
              (box 1 1 1))
            (model
              (part body
                (ports (port target :type "mount.v1"
                  :frame (frame :origin '(10 20 30) :x-axis '(0 1 0) :z-axis '(1 0 0))))
                (box 2 2 2))
              (part latch-instance
                (place-component (latch)
                  :from mount :to (port-ref body target) :normal opposed
                  :roll 15 :offset '(0 0 0.25) :mirror x)))
            "#,
        )
        .expect("all mate modifiers compile");

        fn contains_op(node: &CoreNode, expected: &CoreOperation) -> bool {
            matches!(&node.kind, CoreNodeKind::Call { op, .. } if op == expected)
                || node_children(node)
                    .into_iter()
                    .any(|child| contains_op(child, expected))
        }
        let root = &program.parts[1].root;
        assert!(contains_op(root, &CoreOperation::Frame(CoreFrameOp::Place)));
        assert!(contains_op(
            root,
            &CoreOperation::Transform(CoreTransformOp::Mirror)
        ));
    }

    #[test]
    fn component_parameter_updates_local_geometry_and_port_origin_before_placement() {
        let source = |pivot: f64| {
            format!(
                r#"
                (define-component latch ((number pivot 4))
                  (ports (port mount :type "mount.v1"
                    :frame (frame :origin (list pivot 0 0)
                      :x-axis '(1 0 0) :z-axis '(0 0 1))))
                  (box pivot 2 2))
                (model
                  (part body
                    (ports (port target :type "mount.v1"
                      :frame (frame :origin '(20 0 0)
                        :x-axis '(1 0 0) :z-axis '(0 0 1))))
                    (box 2 2 2))
                  (part latch-instance
                    (place-component (latch :pivot {pivot})
                      :from mount :to (port-ref body target) :normal aligned)))
                "#
            )
        };

        let first = compile_to_legacy_source(&source(5.0)).expect("pivot 5 compiles");
        let second = compile_to_legacy_source(&source(7.0)).expect("pivot 7 compiles");
        assert_ne!(
            first, second,
            "port/geometry override must enter Core identity"
        );
        assert!(first.contains("5"), "{first}");
        assert!(second.contains("7"), "{second}");
        let first_evidence = inspect_component_placement_evidence(&source(5.0), &BTreeMap::new())
            .expect("pivot 5 evidence");
        let second_evidence = inspect_component_placement_evidence(&source(7.0), &BTreeMap::new())
            .expect("pivot 7 evidence");
        assert_eq!(first_evidence[0].placement_frame.origin, [15.0, 0.0, 0.0]);
        assert_eq!(second_evidence[0].placement_frame.origin, [13.0, 0.0, 0.0]);
        assert_ne!(first_evidence, second_evidence);
    }

    #[test]
    fn component_port_axis_expressions_share_signature_overrides() {
        let source = |axis_x: f64, axis_y: f64| {
            format!(
                r#"
                (define-component latch ((number axis-x 1) (number axis-y 0))
                  (ports (port mount :type "mount.v1"
                    :frame (frame :origin '(0 0 0)
                      :x-axis (list axis-x axis-y 0) :z-axis '(0 0 1))))
                  (box 4 2 1))
                (model
                  (part body
                    (ports (port target :type "mount.v1"
                      :frame (frame :origin '(10 0 0)
                        :x-axis '(1 0 0) :z-axis '(0 0 1))))
                    (box 1 1 1))
                  (part latch-instance
                    (place-component (latch :axis-x {axis_x} :axis-y {axis_y})
                      :from mount :to (port-ref body target) :normal aligned)))
                "#
            )
        };

        let x_aligned = compile_to_legacy_source(&source(1.0, 0.0)).expect("x axis compiles");
        let y_aligned = compile_to_legacy_source(&source(0.0, 1.0)).expect("y axis compiles");
        assert_ne!(x_aligned, y_aligned, "axis overrides must change placement");

        let error = compile_to_core_program(&source(0.0, 0.0)).expect_err("zero axis rejected");
        assert!(
            error.message.contains("component `latch` port `mount`"),
            "{error}"
        );
        assert!(error.message.contains("xAxis"), "{error}");
    }

    #[test]
    fn component_port_parameter_scope_matches_expanded_and_runtime_compile_paths() {
        let source = r#"
            (define-component latch ((number pivot 4))
              (ports (port mount :type "mount.v1"
                :params ((pivot pivot))
                :frame (frame :origin (list pivot 0 0)
                  :x-axis '(1 0 0) :z-axis '(0 0 1))))
              (box pivot 2 2))
            (model
              (part body
                (ports (port target :type "mount.v1"
                  :frame (frame :origin '(20 0 0)
                    :x-axis '(1 0 0) :z-axis '(0 0 1))))
                (box 2 2 2))
              (part latch-instance
                (place-component (latch :pivot 6)
                  :from mount :to (port-ref body target) :normal aligned)))
        "#;
        let lowered = lower_component_placement_source(source).expect("placement lower");
        let lowered = lower_component_definitions_source(&lowered).expect("component lower");
        let expanded = compile_to_core_program_from_expanded_ast_legacy(&lowered)
            .expect("expanded compile path");
        let runtime = compile_to_core_program_via_runtime(&lowered).expect("runtime compile path");
        assert_eq!(expanded.parts.len(), runtime.parts.len());
        for (left, right) in expanded.parts.iter().zip(runtime.parts.iter()) {
            assert_eq!(left.key, right.key);
            let env = BTreeMap::new();
            let folded_left = parity_fold_node(&left.root, &env);
            let folded_right = parity_fold_node(&right.root, &env);
            assert_eq!(
                emit_node(&folded_left, &BTreeMap::new(), &BTreeMap::new()),
                emit_node(&folded_right, &BTreeMap::new(), &BTreeMap::new()),
                "part `{}` must fold to the same structure on both paths",
                left.key
            );
        }
    }

    #[test]
    fn component_port_metadata_obeys_component_closedness() {
        let error = compile_to_core_program(
            r#"
            (define-component latch ()
              (ports
                (port mount :type "mount.v1" :params ((clearance parent_clearance))
                  :frame (frame :origin '(0 0 0) :x-axis '(1 0 0) :z-axis '(0 0 1))))
              (box 1 1 1))
            (model (part latch-instance (latch)))
            "#,
        )
        .expect_err("free port metadata binding rejected");
        assert!(error.message.contains("parent_clearance"), "{error}");
        assert!(error.message.contains("latch"), "{error}");
    }

    #[test]
    fn define_component_signature_accepts_param_metadata() {
        let program = compile_to_core_program(
            r#"
            (define-component knob
              ((number d 10 :label "Diameter" :min 4 :max 20 :step 0.5))
              (cylinder d 5))
            (model (part body (knob :d 12)))
            "#,
        )
        .expect("compile");
        let bindings = component_let_bindings(&program.parts[0].root);
        assert_eq!(binding_number(bindings, "d"), 12.0);
    }

    #[test]
    fn component_instantiation_rejects_unknown_keyword() {
        let err = compile_to_core_program(
            r#"
            (define-component knuckle ((number pin_d 8)) (cylinder pin_d 10))
            (model (part a (knuckle :bogus 1)))
            "#,
        )
        .expect_err("unknown keyword rejected");
        let message = err.to_string();
        assert!(message.contains("knuckle"), "{message}");
        assert!(message.contains("bogus"), "{message}");
        assert!(
            message.contains("pin_d"),
            "signature must be named: {message}"
        );
    }

    #[test]
    fn component_instantiation_rejects_missing_required_argument() {
        let err = compile_to_core_program(
            r#"
            (define-component knuckle ((number pin_d)) (cylinder pin_d 10))
            (model (part a (knuckle)))
            "#,
        )
        .expect_err("missing required rejected");
        let message = err.to_string();
        assert!(message.contains("knuckle"), "{message}");
        assert!(message.contains("pin_d"), "{message}");
    }

    #[test]
    fn component_instantiation_rejects_positional_arguments() {
        let err = compile_to_core_program(
            r#"
            (define-component knuckle ((number pin_d 8)) (cylinder pin_d 10))
            (model (part a (knuckle 6)))
            "#,
        )
        .expect_err("positional args rejected");
        let message = err.to_string();
        assert!(message.contains("knuckle"), "{message}");
        assert!(message.contains("keyword"), "{message}");
    }

    #[test]
    fn component_body_rejects_free_variables() {
        let err = compile_to_core_program(
            r#"
            (model
              (params (number width 12))
              (define-component leak ((number d 2)) (box d d width))
              (part a (leak)))
            "#,
        )
        .expect_err("free variable rejected");
        let message = err.to_string();
        assert!(message.contains("leak"), "{message}");
        assert!(message.contains("width"), "{message}");
    }

    #[test]
    fn component_body_allows_local_bindings_and_builtins() {
        let program = compile_to_core_program(
            r#"
            (define-component lug ((number d 4))
              (let* ((r (/ d 2))
                     (h (* r 3)))
                (translate 0 0 (max r 1) (cylinder r h))))
            (model (part body (lug :d 6)))
            "#,
        )
        .expect("locals and builtins are not free variables");
        assert_eq!(program.parts.len(), 1);
    }

    #[test]
    fn component_body_allows_suffixed_unit_literals() {
        let program = compile_to_core_program(
            r#"
            (define-component metric-bracket ((number width 20mm))
              (rotate 90deg 0deg 0deg
                (translate 0mm 2mm 0mm
                  (box width 10mm 5mm))))
            (model (part body (metric-bracket)))
            "#,
        )
        .expect("unit literals are values, not free variables");

        assert_eq!(program.parts.len(), 1);
        let bindings = component_let_bindings(&program.parts[0].root);
        assert_eq!(binding_number(bindings, "width"), 20.0);
    }

    #[test]
    fn component_body_captures_declared_top_level_helper() {
        let program = compile_to_core_program(
            r#"
            (define (metric-box width) (box width 10mm 5mm))
            (define-component bracket ((number width 20mm))
              (translate 0mm 2mm 0mm (metric-box width)))
            (model (part body (bracket)))
            "#,
        )
        .expect("declared helper is a static component dependency");

        let bindings = component_let_bindings(&program.parts[0].root);
        assert_eq!(binding_number(bindings, "width"), 20.0);
    }

    #[test]
    fn components_nest_and_allocate_fresh_node_ids() {
        let program = compile_to_core_program(
            r#"
            (define-component pin ((number d 2)) (cylinder d 10))
            (define-component pair ((number d 2))
              (union
                (pin :d d)
                (translate 5 0 0 (pin :d d))))
            (model
              (part left (pair :d 3))
              (part right (pair)))
            "#,
        )
        .expect("nested components compile");

        assert_eq!(program.parts.len(), 2);
        let mut ids = Vec::new();
        collect_node_ids(&program.parts[0].root, &mut ids);
        collect_node_ids(&program.parts[1].root, &mut ids);
        let unique: BTreeSet<u64> = ids.iter().copied().collect();
        assert_eq!(
            unique.len(),
            ids.len(),
            "expanded node ids must be fresh per instance"
        );
    }

    #[test]
    fn component_expansion_anchors_at_call_site() {
        let program = compile_to_core_program(
            r#"
            (define-component pin ((number d 2)) (cylinder d 10))
            (model (part a (pin :d 3)) (part b (pin)))
            "#,
        )
        .expect("compile");
        assert!(
            program.parts[0].root.span.is_some(),
            "expansion root must carry the call-site span"
        );
        assert!(program.parts[1].root.span.is_some());
        assert_ne!(
            program.parts[0].root.id, program.parts[1].root.id,
            "each instantiation expands with its own nodes"
        );
    }

    #[test]
    fn component_self_recursion_errors_deterministically() {
        let err = compile_to_core_program(
            r#"
            (define-component loop ((number d 2)) (union (loop :d d)))
            (model (part a (loop)))
            "#,
        )
        .expect_err("self recursion rejected");
        let message = err.to_string();
        assert!(message.contains("loop"), "{message}");
        assert!(
            message.contains("cycle") || message.contains("recursi"),
            "{message}"
        );
    }

    #[test]
    fn component_mutual_recursion_errors_deterministically() {
        let err = compile_to_core_program(
            r#"
            (define-component ping ((number d 2)) (union (pong :d d)))
            (define-component pong ((number d 2)) (union (ping :d d)))
            (model (part a (ping)))
            "#,
        )
        .expect_err("mutual recursion rejected");
        let message = err.to_string();
        assert!(
            message.contains("cycle") || message.contains("recursi"),
            "{message}"
        );
    }

    #[test]
    fn component_nesting_depth_is_capped() {
        let mut source = String::new();
        source.push_str("(define-component c0 ((number d 2)) (box d d d))\n");
        for level in 1..=33 {
            source.push_str(&format!(
                "(define-component c{} ((number d 2)) (union (c{} :d d)))\n",
                level,
                level - 1
            ));
        }
        source.push_str("(model (part a (c33)))");
        let err = compile_to_core_program(&source).expect_err("depth cap enforced");
        let message = err.to_string();
        assert!(message.contains("depth"), "{message}");
    }

    fn parity_fold_node(node: &CoreNode, env: &BTreeMap<String, CoreNode>) -> CoreNode {
        if let Ok(value) = evaluate_core_number("parity", node, env) {
            return CoreNode::new(
                NodeId::new(0),
                CoreNodeKind::Literal(crate::ecky_core_ir::CoreLiteral::Number(value)),
                CoreValueKind::Number,
            );
        }
        let kind = match &node.kind {
            CoreNodeKind::Let { bindings, body } => {
                let mut nested = env.clone();
                for binding in bindings {
                    nested.insert(binding.name.clone(), binding.value.clone());
                }
                return parity_fold_node(body, &nested);
            }
            CoreNodeKind::Reference(CoreReference::Local(name)) if env.contains_key(name) => {
                return parity_fold_node(&env[name].clone(), env);
            }
            CoreNodeKind::Call { op, args, keywords } => CoreNodeKind::Call {
                op: op.clone(),
                args: args.iter().map(|arg| parity_fold_node(arg, env)).collect(),
                keywords: keywords
                    .iter()
                    .map(|keyword| CoreKeywordArg {
                        name: keyword.name.clone(),
                        value: match &keyword.value {
                            CoreKeywordValue::Expr(value) => {
                                CoreKeywordValue::Expr(parity_fold_node(value, env))
                            }
                            CoreKeywordValue::Selector { source, payload } => {
                                CoreKeywordValue::Selector {
                                    source: parity_fold_node(source, env),
                                    payload: payload.clone(),
                                }
                            }
                        },
                    })
                    .collect(),
            },
            CoreNodeKind::List(items) => CoreNodeKind::List(
                items
                    .iter()
                    .map(|item| parity_fold_node(item, env))
                    .collect(),
            ),
            other => other.clone(),
        };
        let value_kind = node.value_kind;
        CoreNode::new(NodeId::new(0), kind, value_kind)
    }

    // --- T3: verify clause travel ---

    fn verify_tags(program: &CoreProgram) -> Vec<String> {
        program
            .constraints
            .verify_clauses
            .iter()
            .filter_map(|clause| match clause.tag.items.first() {
                Some(CoreVerifyValue::Symbol(tag)) => Some(tag.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn component_verify_clauses_travel_with_each_instantiation() {
        let program = compile_to_core_program(
            r#"
            (define-component knuckle
              ((number pin_d 8) (number clearance 0.3))
              (verify
                (tag clearance_check)
                (metric min_wall_thickness "body")
                (expect (>= value 1)))
              (cylinder (+ pin_d clearance) 10))
            (model
              (part hinge_a (knuckle :pin_d 6))
              (part hinge_b (knuckle)))
            "#,
        )
        .expect("compile");

        let tags = verify_tags(&program);
        assert!(
            tags.contains(&"hinge_a/clearance_check".to_string()),
            "expected namespaced tag for hinge_a, got {tags:?}"
        );
        assert!(
            tags.contains(&"hinge_b/clearance_check".to_string()),
            "expected namespaced tag for hinge_b, got {tags:?}"
        );
        assert_eq!(program.constraints.verify_clauses.len(), 2);
    }

    #[test]
    fn nested_component_verify_clauses_travel_to_instantiating_part() {
        let program = compile_to_core_program(
            r#"
            (define-component pin ((number d 2))
              (verify (tag pin_ok) (metric min_wall_thickness "body") (expect (>= value 1)))
              (cylinder d 10))
            (define-component pair ((number d 2))
              (union (pin :d d) (translate 5 0 0 (pin :d d))))
            (model (part left (pair :d 3)))
            "#,
        )
        .expect("compile");

        let tags = verify_tags(&program);
        assert_eq!(
            tags,
            vec!["left/pin_ok".to_string()],
            "nested verify must namespace by the instantiating part and dedupe identical clauses"
        );
    }

    #[test]
    fn component_verify_clauses_match_on_both_compile_paths() {
        let source = r#"
            (define-component pin ((number d 2))
              (verify (tag pin_ok) (metric min_wall_thickness "body") (expect (>= value 1)))
              (cylinder d 10))
            (model (part a (pin :d 3)))
        "#;
        let lowered = lower_component_definitions_source(source).expect("lowering");
        let expanded = compile_to_core_program_from_expanded_ast(&lowered).expect("expanded");
        let runtime = compile_to_core_program_via_runtime(&lowered).expect("runtime");
        assert_eq!(
            expanded.constraints.verify_clauses,
            runtime.constraints.verify_clauses
        );
        assert_eq!(verify_tags(&expanded), vec!["a/pin_ok".to_string()]);
    }

    #[test]
    fn top_level_verify_clauses_are_unchanged_by_component_lowering() {
        let program = compile_to_core_program(
            r#"
            (define-component stub ((number size 4)) (box size size size))
            (model
              (verify
                (tag body_shell)
                (metric min_wall_thickness "body")
                (expect (>= value 2)))
              (part body (stub :size 2)))
            "#,
        )
        .expect("compile");
        assert_eq!(verify_tags(&program), vec!["body_shell".to_string()]);
    }

    #[test]
    fn component_compile_paths_agree_after_static_fold() {
        let source = r#"
            (define-component knuckle
              ((number pin_d 8) (number clearance 0.3))
              (difference
                (cylinder (* 2 pin_d) 10)
                (cylinder (+ pin_d clearance) 12)))
            (model
              (part hinge_a (knuckle :pin_d 6))
              (part hinge_b (knuckle)))
        "#;
        let lowered = lower_component_definitions_source(source).expect("lowering");
        let expanded = compile_to_core_program_from_expanded_ast(&lowered).expect("expanded path");
        let runtime = compile_to_core_program_via_runtime(&lowered).expect("runtime path");

        assert_eq!(expanded.parts.len(), runtime.parts.len());
        assert_eq!(
            format!("{:?}", expanded.parameters),
            format!("{:?}", runtime.parameters)
        );
        for (left, right) in expanded.parts.iter().zip(runtime.parts.iter()) {
            assert_eq!(left.key, right.key);
            let env = BTreeMap::new();
            let folded_left = parity_fold_node(&left.root, &env);
            let folded_right = parity_fold_node(&right.root, &env);
            assert_eq!(
                format!("{:#?}", folded_left),
                format!("{:#?}", folded_right),
                "part `{}` must fold to the same structure on both paths",
                left.key
            );
        }
    }

    fn assert_point_list(node: &CoreNode, len: usize, kind: CoreValueKind, label: &str) {
        let CoreNodeKind::List(points) = &node.kind else {
            panic!("expected {label} point list, got {:?}", node.kind);
        };
        assert_eq!(points.len(), len, "{label} point count");
        assert!(
            points.iter().all(|point| point.value_kind == kind),
            "{label} point kind"
        );
    }

    fn count_custom_calls(node: &CoreNode, name: &str) -> usize {
        let here = match &node.kind {
            CoreNodeKind::Call {
                op: CoreOperation::Custom(op_name),
                ..
            } if op_name == name => 1,
            _ => 0,
        };
        here + node_children(node)
            .into_iter()
            .map(|child| count_custom_calls(child, name))
            .sum::<usize>()
    }

    fn node_children(node: &CoreNode) -> Vec<&CoreNode> {
        match &node.kind {
            CoreNodeKind::Literal(_) | CoreNodeKind::Reference(_) => Vec::new(),
            CoreNodeKind::Build { bindings, result } => bindings
                .iter()
                .map(|binding| &binding.value)
                .chain(std::iter::once(result.as_ref()))
                .collect(),
            CoreNodeKind::Let { bindings, body } => bindings
                .iter()
                .map(|binding| &binding.value)
                .chain(std::iter::once(body.as_ref()))
                .collect(),
            CoreNodeKind::If {
                condition,
                then_branch,
                else_branch,
            } => vec![
                condition.as_ref(),
                then_branch.as_ref(),
                else_branch.as_ref(),
            ],
            CoreNodeKind::Call { args, keywords, .. } => args
                .iter()
                .chain(keywords.iter().map(|keyword| keyword.source_node()))
                .collect(),
            CoreNodeKind::Range { start, end } => vec![start.as_ref(), end.as_ref()],
            CoreNodeKind::Map { sources, body, .. } => sources
                .iter()
                .chain(std::iter::once(body.as_ref()))
                .collect(),
            CoreNodeKind::Apply { args, list, .. } => {
                args.iter().chain(std::iter::once(list.as_ref())).collect()
            }
            CoreNodeKind::List(items) | CoreNodeKind::Group(items) => items.iter().collect(),
        }
    }

    // T0: Compatibility lock tests — freeze current behavior before component work

    #[cfg(feature = "workspace-fixtures")]
    #[test]
    fn fixture_lock_captures_stable_node_keys_for_all_parts() {
        let snapshot_path = repository_root()
            .join("src-tauri/tests/snapshots/component-unification/fixture-lock.snap");
        let fixtures_dir = repository_root().join("model-runtime/examples");

        let mut entries: Vec<_> = std::fs::read_dir(&fixtures_dir)
            .expect("fixture dir exists")
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.path()
                    .extension()
                    .map(|ext| ext == "ecky")
                    .unwrap_or(false)
            })
            .collect();
        entries.sort_by_key(|e| e.path());

        let mut snapshot_content = String::new();
        for entry in entries {
            let path = entry.path();
            let fixture_name = path
                .file_stem()
                .and_then(|n| n.to_str())
                .unwrap_or("unknown");
            let source = std::fs::read_to_string(&path).expect("read fixture");

            match compile_to_core_program(&source) {
                Ok(program) => {
                    snapshot_content.push_str(&format!("fixture: {}\n", fixture_name));
                    for part in &program.parts {
                        if let Some(span) = part.root.span {
                            let start = span.start as usize;
                            let end = span.end as usize;
                            if start < end && end <= source.len() {
                                if source.is_char_boundary(start) && source.is_char_boundary(end) {
                                    use sha2::{Digest, Sha256};
                                    let mut hasher = Sha256::new();
                                    hasher.update(b"freecad-part-root|");
                                    hasher.update(part.key.as_bytes());
                                    hasher.update(b"|");
                                    hasher.update(&source.as_bytes()[start..end]);
                                    let stable_key = format!("sha256:{:x}", hasher.finalize());
                                    snapshot_content.push_str(&format!(
                                        "  part: {} key: {}\n",
                                        part.key, stable_key
                                    ));
                                } else {
                                    snapshot_content.push_str(&format!(
                                        "  part: {} key: invalid-boundary\n",
                                        part.key
                                    ));
                                }
                            } else {
                                snapshot_content
                                    .push_str(&format!("  part: {} key: invalid-span\n", part.key));
                            }
                        } else {
                            snapshot_content
                                .push_str(&format!("  part: {} key: no-span\n", part.key));
                        }
                    }
                }
                Err(_) => {
                    snapshot_content.push_str(&format!("skip: {}\n", fixture_name));
                }
            }
        }

        if !snapshot_path.exists() {
            std::fs::create_dir_all(snapshot_path.parent().unwrap()).expect("create snapshot dir");
            std::fs::write(&snapshot_path, &snapshot_content).expect("write snapshot");
            panic!(
                "snapshot materialized at {} — rerun test",
                snapshot_path.display()
            );
        }

        let expected = std::fs::read_to_string(&snapshot_path).expect("read snapshot");
        if snapshot_content != expected {
            panic!(
                "fixture-lock snapshot mismatch:\n\nExpected:\n{}\n\nGot:\n{}",
                expected, snapshot_content
            );
        }
    }

    #[cfg(feature = "workspace-fixtures")]
    #[test]
    fn emit_spelling_lock_preserves_clause_heads_in_roundtrip() {
        let fixtures_dir = repository_root().join("model-runtime/examples");

        let mut entries: Vec<_> = std::fs::read_dir(&fixtures_dir)
            .expect("fixture dir exists")
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.path()
                    .extension()
                    .map(|ext| ext == "ecky")
                    .unwrap_or(false)
            })
            .collect();
        entries.sort_by_key(|e| e.path());

        for entry in entries {
            let path = entry.path();
            let fixture_name = path
                .file_stem()
                .and_then(|n| n.to_str())
                .unwrap_or("unknown");
            let source = std::fs::read_to_string(&path).expect("read fixture");

            if let Ok(program) = compile_to_core_program(&source) {
                let re_emitted = emit_program(&program);

                // Extract top-level clause heads from both source and re-emitted
                let extract_clause_heads = |text: &str| -> Vec<String> {
                    let mut heads = Vec::new();
                    let Some(model_start) = text.find("(model") else {
                        return heads;
                    };
                    let mut depth = 0;
                    let mut in_string = false;
                    let mut escaped = false;
                    let mut in_comment = false;
                    let chars = text[model_start..].char_indices().collect::<Vec<_>>();
                    for (index, (_, ch)) in chars.iter().enumerate() {
                        if in_comment {
                            if *ch == '\n' {
                                in_comment = false;
                            }
                            continue;
                        }
                        if in_string {
                            if escaped {
                                escaped = false;
                            } else if *ch == '\\' {
                                escaped = true;
                            } else if *ch == '"' {
                                in_string = false;
                            }
                            continue;
                        }
                        match *ch {
                            ';' => in_comment = true,
                            '"' => in_string = true,
                            '(' => {
                                if depth == 1 {
                                    let head = chars[index + 1..]
                                        .iter()
                                        .skip_while(|(_, ch)| ch.is_whitespace())
                                        .map(|(_, ch)| *ch)
                                        .take_while(|ch| {
                                            !ch.is_whitespace() && *ch != '(' && *ch != ')'
                                        })
                                        .collect::<String>();
                                    if matches!(
                                        head.as_str(),
                                        "params" | "part" | "feature" | "verify" | "meta"
                                    ) {
                                        heads.push(head);
                                    }
                                }
                                depth += 1;
                            }
                            ')' => {
                                depth -= 1;
                                if depth == 0 {
                                    break;
                                }
                            }
                            _ => {}
                        }
                    }
                    heads
                };

                let source_heads = extract_clause_heads(&source);
                let re_emitted_heads = extract_clause_heads(&re_emitted);

                assert_eq!(
                    source_heads, re_emitted_heads,
                    "fixture {} clause head mismatch (model/part/feature/params/verify must be preserved)",
                    fixture_name
                );
            }
        }
    }

    #[cfg(feature = "workspace-fixtures")]
    #[test]
    fn core_program_digest_lock_captures_structural_stability() {
        let snapshot_path = repository_root()
            .join("src-tauri/tests/snapshots/component-unification/core-digest.snap");
        let fixtures_dir = repository_root().join("model-runtime/examples");

        let mut entries: Vec<_> = std::fs::read_dir(&fixtures_dir)
            .expect("fixture dir exists")
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.path()
                    .extension()
                    .map(|ext| ext == "ecky")
                    .unwrap_or(false)
            })
            .collect();
        entries.sort_by_key(|e| e.path());

        let mut snapshot_content = String::new();
        for entry in entries {
            let path = entry.path();
            let fixture_name = path
                .file_stem()
                .and_then(|n| n.to_str())
                .unwrap_or("unknown");
            let source = std::fs::read_to_string(&path).expect("read fixture");

            match compile_to_core_program(&source) {
                Ok(program) => {
                    // SourceFileId comes from Steel's process-global source registry and
                    // depends on how many sources other tests parsed first; authored span
                    // injection also rewrites source-location metadata. Mask both so the
                    // digest only locks program structure.
                    let debug_repr = SOURCE_FILE_ID_RE
                        .replace_all(&format!("{:#?}", program), "SourceFileId(_)")
                        .into_owned();
                    let debug_repr = SOURCE_SPAN_RE
                        .replace_all(&debug_repr, "SourceSpan { file: _, start: _, end: _ }")
                        .into_owned();
                    use sha2::{Digest, Sha256};
                    let mut hasher = Sha256::new();
                    hasher.update(debug_repr.as_bytes());
                    let digest = format!("{:x}", hasher.finalize());
                    snapshot_content.push_str(&format!("{}: {}\n", fixture_name, digest));
                }
                Err(_) => {
                    snapshot_content.push_str(&format!("{}: skip\n", fixture_name));
                }
            }
        }

        if !snapshot_path.exists() {
            std::fs::create_dir_all(snapshot_path.parent().unwrap()).expect("create snapshot dir");
            std::fs::write(&snapshot_path, &snapshot_content).expect("write snapshot");
            panic!(
                "snapshot materialized at {} — rerun test",
                snapshot_path.display()
            );
        }

        let expected = std::fs::read_to_string(&snapshot_path).expect("read snapshot");
        if snapshot_content != expected {
            panic!(
                "core-digest snapshot mismatch:\n\nExpected:\n{}\n\nGot:\n{}",
                expected, snapshot_content
            );
        }
    }

    #[cfg(feature = "workspace-fixtures")]
    #[test]
    fn permissive_units_lock_keeps_existing_fixture_emit_digests() {
        let snapshot_path =
            repository_root().join("src-tauri/tests/snapshots/units/permissive-emit-digest.snap");
        let fixture_roots = [
            ("examples", repository_root().join("model-runtime/examples")),
            (
                "surface",
                repository_root().join("src-tauri/tests/fixtures/cad/surface"),
            ),
        ];

        let mut snapshot_content = String::new();
        for (group, root) in fixture_roots {
            let mut entries: Vec<_> = std::fs::read_dir(&root)
                .expect("fixture dir exists")
                .filter_map(|e| e.ok())
                .filter(|e| {
                    e.path()
                        .extension()
                        .map(|ext| ext == "ecky")
                        .unwrap_or(false)
                })
                .collect();
            entries.sort_by_key(|e| e.path());

            for entry in entries {
                let path = entry.path();
                let fixture_name = path
                    .file_stem()
                    .and_then(|n| n.to_str())
                    .unwrap_or("unknown");
                let source = std::fs::read_to_string(&path).expect("read fixture");

                match compile_to_core_program(&source) {
                    Ok(program) => {
                        use sha2::{Digest, Sha256};
                        let emitted = emit_program(&program);
                        let mut hasher = Sha256::new();
                        hasher.update(emitted.as_bytes());
                        let digest = format!("{:x}", hasher.finalize());
                        snapshot_content.push_str(&format!("{group}/{fixture_name}: {digest}\n"));
                    }
                    Err(_) => {
                        snapshot_content.push_str(&format!("{group}/{fixture_name}: skip\n"));
                    }
                }
            }
        }

        if !snapshot_path.exists() {
            std::fs::create_dir_all(snapshot_path.parent().unwrap()).expect("create snapshot dir");
            std::fs::write(&snapshot_path, &snapshot_content).expect("write snapshot");
            panic!(
                "snapshot materialized at {} — rerun test",
                snapshot_path.display()
            );
        }

        let expected = std::fs::read_to_string(&snapshot_path).expect("read snapshot");
        if snapshot_content != expected {
            panic!(
                "permissive-units emit digest snapshot mismatch:\n\nExpected:\n{}\n\nGot:\n{}",
                expected, snapshot_content
            );
        }
    }

    #[test]
    fn let_star_binding_referenced_in_append_compiles() {
        let src = r#"
(model
(params (number tube_od 22) (number wall 2.4) (number clip_gap 2.2))
(let* ((or (/ tube_od 2))
       (ir (- or wall))
       (cr (+ or wall))
       (step-a (* 0.5 3.14159265))
       (n-pts-a 16)
       (arc-a (map (lambda (i)
         (let* ((t (/ i n-pts-a))
                (a (+ step-a (* t (- 1.5707963 step-a)))))
           (list (* ir (cos a)) (* ir (sin a)))))
         (range n-pts-a)))
       (ox-end (list (* cr (cos step-a)) (* cr (sin step-a))))
       (path (append arc-a (list ox-end (list (- clip_gap) ir))
                     (reverse (map (lambda (p) (list (car p) (- (cadr p)))) arc-a)))))
(part clip (extrude (polygon path) 2))))"#;
        let program = compile_to_core_program(src).expect("compile");
        assert_eq!(program.parts.len(), 1);
        assert_eq!(program.parts[0].key, "clip");
        // The polygon path cannot be flattened at compile time (its point
        // lists depend on parameters through `map`), so it must lower to a
        // deferred `append` call for backends to evaluate.
        fn find_custom_call(node: &CoreNode, name: &str) -> bool {
            match &node.kind {
                CoreNodeKind::Call { op, args, keywords } => {
                    matches!(op, crate::ecky_core_ir::CoreOperation::Custom(op_name) if op_name == name)
                        || args.iter().any(|arg| find_custom_call(arg, name))
                        || keywords
                            .iter()
                            .any(|keyword| find_custom_call(keyword.source_node(), name))
                }
                CoreNodeKind::Let { bindings, body } => {
                    bindings
                        .iter()
                        .any(|binding| find_custom_call(&binding.value, name))
                        || find_custom_call(body, name)
                }
                CoreNodeKind::List(items) | CoreNodeKind::Group(items) => {
                    items.iter().any(|item| find_custom_call(item, name))
                }
                CoreNodeKind::Map { sources, body, .. } => {
                    sources.iter().any(|source| find_custom_call(source, name))
                        || find_custom_call(body, name)
                }
                CoreNodeKind::Apply { args, list, .. } => {
                    args.iter().any(|arg| find_custom_call(arg, name))
                        || find_custom_call(list, name)
                }
                _ => false,
            }
        }
        assert!(
            find_custom_call(&program.parts[0].root, "append"),
            "expected deferred `append` call in part root"
        );
        assert!(
            find_custom_call(&program.parts[0].root, "reverse"),
            "expected deferred `reverse` call in part root"
        );
    }

    #[test]
    fn define_inside_model_rejected_with_let_star_hint() {
        let err = compile_to_core_program(
            r#"
            (model
              (params (number frame_length 160))
              (define wall 3)
              (part body (box frame_length wall 10)))
            "#,
        )
        .expect_err("define inside model must be rejected");

        let message = err.to_string();
        assert!(
            message.contains("`(define ...)` is not supported"),
            "{message}"
        );
        assert!(message.contains("let*"), "{message}");
    }

    #[test]
    fn define_with_param_ref_inside_model_rejected_clearly() {
        // This was the original "toy gun spring" failure: the body used
        // (define x (- frame_length 10)) inside model and got a misleading
        // TypeMismatch from Steel's eager evaluator. The guard must intercept
        // before Steel runs and name let* as the fix.
        let err = compile_to_core_program(
            r#"
            (model
              (params (number frame_length 160))
              (define half_len (- frame_length 2))
              (part body (cylinder half_len 10)))
            "#,
        )
        .expect_err("define inside model must be rejected before Steel");

        let message = err.to_string();
        assert!(
            message.contains("`(define ...)` is not supported"),
            "{message}"
        );
        // Must NOT leak Steel's internal TypeMismatch.
        assert!(
            !message.contains("TypeMismatch"),
            "define guard should fire before Steel evaluation: {message}"
        );
        assert!(message.contains("let*"), "{message}");
    }

    #[test]
    fn define_function_top_level_still_allowed() {
        // Function defines at top level (outside model) are the documented
        // helper-function pattern and must continue to work.
        let program = compile_to_core_program(
            r#"
            (define (double x) (* x 2))
            (model
              (params (number width 10))
              (part body (box (double width) 10 5)))
            "#,
        )
        .expect("top-level function define should compile");

        assert_eq!(program.parts.len(), 1);
    }

    #[test]
    fn define_value_top_level_literal_still_allowed() {
        // Value defines of constants at top level (no param reference) are
        // legitimate and must continue to work.
        let program = compile_to_core_program(
            r#"
            (define wall 3)
            (model
              (params (number length 50))
              (part body (box length wall 10)))
            "#,
        )
        .expect("top-level value define (literal) should compile");

        assert_eq!(program.parts.len(), 1);
    }

    #[test]
    fn polyhedron_compiles_as_typed_custom_solid_with_mesh_keywords() {
        let source = r#"(model
          (part tetra
            (polyhedron
              :vertices ((0 0 0) (10 0 0) (0 10 0) (0 0 10))
              :triangles ((0 2 1) (0 1 3) (1 2 3) (2 0 3)))))"#;
        let program = compile_to_core_program(source).expect("polyhedron compile");
        let CoreNodeKind::Call { op, keywords, .. } = &program.parts[0].root.kind else {
            panic!("expected polyhedron call");
        };
        assert!(matches!(op, CoreOperation::Custom(name) if name == "polyhedron"));
        assert_eq!(program.parts[0].root.value_kind, CoreValueKind::Solid);
        assert_eq!(
            keywords
                .iter()
                .map(|keyword| keyword.name.as_str())
                .collect::<Vec<_>>(),
            vec!["vertices", "triangles"]
        );
        assert!(program.parts[0].root.span.is_some(), "root span required");
    }

    #[test]
    fn import_stl_requires_preparation_keywords_as_a_pair() {
        let err = compile_to_core_program(
            r#"(model (part body (import-stl "/tmp/part.stl" :target-triangles 8)))"#,
        )
        .expect_err("target-triangles without max-error must fail");

        let message = err.to_string();
        assert!(message.contains("import-stl"), "{message}");
        assert!(message.contains(":max-error"), "{message}");
    }

    #[test]
    fn import_stl_normalizes_preparation_policy_from_keywords() {
        let program = compile_to_core_program(
            r#"(model (part body (import-stl "/tmp/part.stl" :target-triangles 4000 :max-error 0.05)))"#,
        )
        .expect("prepared import must compile");
        let policy = program.parts[0]
            .root
            .stl_preparation_policy()
            .expect("policy normalization")
            .expect("prepared import should normalize");

        assert!(matches!(
            policy.target_triangles.kind,
            CoreNodeKind::Literal(CoreLiteral::Number(4000.0))
        ));
        assert!(matches!(
            policy.max_error.kind,
            CoreNodeKind::Literal(CoreLiteral::Number(value)) if (value - 0.05).abs() < f64::EPSILON
        ));
        assert!(matches!(
            policy.preserve_boundaries.kind,
            CoreNodeKind::Literal(CoreLiteral::Boolean(true))
        ));
    }

    #[test]
    fn import_stl_without_preparation_keywords_stays_legacy() {
        let program =
            compile_to_core_program(r#"(model (part body (import-stl "/tmp/part.stl")))"#)
                .expect("legacy import must compile");

        assert!(
            program.parts[0]
                .root
                .stl_preparation_policy()
                .expect("policy normalization")
                .is_none(),
            "legacy import should not synthesize preparation policy"
        );
    }

    #[test]
    fn mesh_literal_requires_vertices_and_triangles_during_compile_validation() {
        let err = compile_to_core_program(
            r#"(model (part open (mesh :vertices ((0 0 0) (1 0 0) (0 1 0)))))"#,
        )
        .expect_err("missing triangles must fail before render");
        let message = err.to_string();
        assert!(message.contains("mesh"), "{message}");
        assert!(message.contains(":triangles"), "{message}");
    }

    #[test]
    fn open_mesh_compiles_as_mesh_kind_not_solid() {
        let program = compile_to_core_program(
            r#"(model (part open (mesh :vertices ((0 0 0) (1 0 0) (0 1 0)) :triangles ((0 1 2)))))"#,
        )
        .expect("open mesh compile");
        assert_eq!(program.parts[0].root.value_kind, CoreValueKind::Mesh);
    }

    #[test]
    fn mesh_literal_requires_point3_vertices_during_compile_validation() {
        let err = compile_to_core_program(
            r#"(model (part bad (mesh :vertices ((0 0) (1 0 0) (0 1 0)) :triangles ((0 1 2)))))"#,
        )
        .expect_err("2D vertex must fail before render");
        let message = err.to_string();
        assert!(message.contains("vertices"), "{message}");
        assert!(message.contains("3D point"), "{message}");
    }

    #[test]
    fn mesh_literal_rejects_non_integer_triangle_index_during_compile_validation() {
        let err = compile_to_core_program(
            r#"(model (part bad (mesh :vertices ((0 0 0) (1 0 0) (0 1 0)) :triangles ((0 1 1.5)))))"#,
        )
        .expect_err("fractional index must fail before render");
        let message = err.to_string();
        assert!(message.contains("triangle 0"), "{message}");
        assert!(message.contains("integer"), "{message}");
    }

    #[test]
    fn mesh_literal_rejects_out_of_range_index_during_compile_validation() {
        let err = compile_to_core_program(
            r#"(model (part bad (mesh :vertices ((0 0 0) (1 0 0) (0 1 0)) :triangles ((0 1 3)))))"#,
        )
        .expect_err("out-of-range index must fail before render");
        let message = err.to_string();
        assert!(message.contains("triangle 0"), "{message}");
        assert!(message.contains("index 3"), "{message}");
        assert!(message.contains("3 vertices"), "{message}");
    }

    #[test]
    fn heightfield_rejects_non_positive_dimensions_during_compile_validation() {
        let err = compile_to_core_program(
            r#"(model (part bad (heightfield "/tmp/map.png" :width 0 :depth 20 :relief-height 4 :base-thickness 1 :invert #f)))"#,
        )
        .expect_err("zero width must fail before image decode");
        let message = err.to_string();
        assert!(message.contains("heightfield"), "{message}");
        assert!(message.contains(":width"), "{message}");
        assert!(message.contains("greater than zero"), "{message}");
    }

    #[test]
    fn heightfield_image_parameter_compiles_with_typed_dimensions_and_span() {
        let program = compile_to_core_program(
            r#"(model
              (params (image heightmap "" :label "Height map"))
              (part relief
                (heightfield heightmap
                  :width 100 :depth 70 :relief-height 4 :base-thickness 1.2 :invert #f)))"#,
        )
        .expect("typed heightfield compile");
        let root = &program.parts[0].root;
        let CoreNodeKind::Call { op, args, keywords } = &root.kind else {
            panic!("expected heightfield call");
        };
        assert!(matches!(op, CoreOperation::Custom(name) if name == "heightfield"));
        assert_eq!(root.value_kind, CoreValueKind::Solid);
        assert_eq!(args.len(), 1);
        assert_eq!(keywords.len(), 5);
        assert!(root.span.is_some());
    }

    #[test]
    fn procedural_mesh_budget_rejects_before_steel_expansion() {
        let source = r#"(model
          (part too-large
            (mesh
              :vertices
                (map (lambda (i) (list i 0 0)) (range 0 100001))
              :triangles ((0 1 2)))))"#;
        let err = compile_to_core_program(source).expect_err("oversized range must reject");
        assert_eq!(err.kind, CompilerErrorKind::UnsupportedFeature);
        assert!(err.message.contains("vertices count 100001"), "{err}");
        assert!(err.message.contains("allowed count 100000"), "{err}");
        assert!(err.message.contains("before Steel lowering"), "{err}");
    }
}
