// Standalone native BDD probe. Build with ECKY_DIRECT_OCCT_RUNNER_TEST=1
// scripts/build_direct_occt_runner.sh; no Rust/Cargo harness involved.
#include <cassert>
#include <filesystem>
#include <fstream>
#include <string>

#include <BOPAlgo_PaveFiller.hxx>
#include <BRepAlgoAPI_Section.hxx>

#define main direct_occt_runner_program_main
#include "direct_occt_runner.cpp"
#undef main

namespace fs = std::filesystem;

namespace {

Arg number(double value) {
    Arg arg;
    arg.kind = Arg::Kind::Number;
    arg.number_value = value;
    return arg;
}

Arg ref(std::uint64_t value) {
    Arg arg;
    arg.kind = Arg::Kind::Ref;
    arg.ref_value = value;
    return arg;
}

Arg point3(double x, double y, double z) {
    Arg arg;
    arg.kind = Arg::Kind::Point3;
    arg.point3_value = {x, y, z};
    return arg;
}

Arg list(std::vector<Arg> values) {
    Arg arg;
    arg.kind = Arg::Kind::List;
    arg.list_value = std::move(values);
    return arg;
}

Arg text_arg(std::string value) {
    Arg arg;
    arg.kind = Arg::Kind::Text;
    arg.text_value = std::move(value);
    return arg;
}

Command command(std::uint64_t output, std::string op, std::vector<Arg> args) {
    Command result;
    result.output = output;
    result.op = std::move(op);
    result.args = std::move(args);
    return result;
}

Keyword keyword(std::string name, Arg value) {
    Keyword result;
    result.name = std::move(name);
    result.kind = Keyword::Kind::Arg;
    result.value = std::move(value);
    return result;
}

Keyword selector_keyword(std::string name, std::string target_id) {
    Keyword result;
    result.name = std::move(name);
    result.kind = Keyword::Kind::Selector;
    result.selector_payload = SelectorPayload{
        SelectorPayloadType::TargetIds, SelectorKind::Edge, {std::move(target_id)}, {}};
    return result;
}

Part branch(std::string id, double final_x) {
    Part part;
    part.part_id = std::move(id);
    part.label = part.part_id;
    part.root = 4;
    part.commands = {
        command(1, "sphere", {number(5)}),
        command(2, "translate", {number(6), number(0), number(0), ref(1)}),
        command(3, "union", {ref(1), ref(2)}),
        command(4, "translate", {number(final_x), number(0), number(0), ref(3)}),
    };
    return part;
}

Plan two_branch_plan(double final_x = 0) {
    Plan plan;
    plan.schema_version = 1;
    plan.plan_id = "native-dag-test";
    plan.parts = {branch("left", final_x), branch("right", final_x + 30)};
    return plan;
}

Part same_semantics_with_new_transient_ids() {
    Part part;
    part.part_id = "replanned-part-id";
    part.label = "new source label";
    part.root = 104;
    part.commands = {
        command(101, "sphere", {number(5)}),
        command(102, "translate", {number(6), number(0), number(0), ref(101)}),
        command(103, "union", {ref(101), ref(102)}),
        command(104, "translate", {number(0), number(0), number(0), ref(103)}),
    };
    return part;
}

double signed_volume(const std::vector<ShapeRecord>& parts) {
    double total = 0;
    for (const ShapeRecord& part : parts) {
        GProp_GProps props;
        BRepGProp::VolumeProperties(part.shape, props);
        total += props.Mass();
    }
    return total;
}

std::array<double, 6> bounds(const std::vector<ShapeRecord>& parts) {
    Bnd_Box box;
    for (const ShapeRecord& part : parts) BRepBndLib::Add(part.shape, box);
    double xmin, ymin, zmin, xmax, ymax, zmax;
    box.Get(xmin, ymin, zmin, xmax, ymax, zmax);
    return {xmin, ymin, zmin, xmax, ymax, zmax};
}

std::array<double, 6> shape_bounds(const TopoDS_Shape& shape) {
    Bnd_Box box;
    BRepBndLib::Add(shape, box);
    double xmin, ymin, zmin, xmax, ymax, zmax;
    box.Get(xmin, ymin, zmin, xmax, ymax, zmax);
    return {xmin, ymin, zmin, xmax, ymax, zmax};
}

double shape_volume(const TopoDS_Shape& shape) {
    GProp_GProps props;
    BRepGProp::VolumeProperties(shape, props);
    return props.Mass();
}

std::vector<double> circular_edge_radii(const TopoDS_Shape& shape) {
    std::vector<double> radii;
    for (TopExp_Explorer edges(shape, TopAbs_EDGE); edges.More(); edges.Next()) {
        BRepAdaptor_Curve curve(TopoDS::Edge(edges.Current()));
        if (curve.GetType() == GeomAbs_Circle) radii.push_back(curve.Circle().Radius());
    }
    return radii;
}

std::array<double, 6> middle_curved_section_bounds(const TopoDS_Shape& swept) {
    // The cubic test path crosses x=10 at its midpoint, with tangent parallel
    // to x. Intersecting with this plane measures the interior section rather
    // than relying on the two circular cap edges.
    const gp_Pln middle_plane(gp_Pnt(10.0, 0.0, 0.0), gp_Dir(1.0, 0.0, 0.0));
    const TopoDS_Shape plane_face = BRepBuilderAPI_MakeFace(
        middle_plane, -100.0, 100.0, -100.0, 100.0).Shape();
    BRepAlgoAPI_Section section(swept, plane_face, Standard_False);
    section.Build();
    assert(section.IsDone());
    return shape_bounds(section.Shape());
}

void given_linear_sweep_when_path_has_authored_corners_then_all_corners_shape_sweep() {
    const TopoDS_Shape profile = make_circle_face(2.0);
    const TopoDS_Shape path = make_path_wire({
        {0.0, 0.0, 0.0}, {20.0, 0.0, 0.0}, {20.0, 20.0, 0.0},
    });
    const TopoDS_Shape swept = sweep_shape(profile, path, false);
    assert(shape_has_solid(swept));
    assert(BRepCheck_Analyzer(swept).IsValid());

    const auto box = shape_bounds(swept);
    const double volume = shape_volume(swept);
    assert(volume > 380.0);
    assert(box[3] >= 22.5);
}

void given_multi_point_linear_sweep_when_path_has_corners_then_volume_tracks_full_path() {
    const TopoDS_Shape profile = make_circle_face(2.0);
    const TopoDS_Shape path = make_path_wire({
        {0.0, 0.0, 0.0}, {10.0, 0.0, 0.0}, {10.0, 10.0, 0.0},
        {20.0, 10.0, 0.0}, {20.0, 20.0, 0.0},
    });
    const TopoDS_Shape swept = sweep_shape(profile, path, false);
    assert(shape_has_solid(swept));
    assert(BRepCheck_Analyzer(swept).IsValid());
    const auto box = shape_bounds(swept);
    const double volume = shape_volume(swept);
    assert(volume > 380.0);
    assert(box[3] > 20.0 && box[4] >= 19.9);
}

void given_curved_sampled_sweep_when_profile_is_round_then_section_keeps_nine_by_nine_span() {
    const TopoDS_Shape profile = make_circle_face(4.5);
    const TopoDS_Shape path = make_bezier_path_wire({
        {0.0, 0.0, 0.0}, {0.0, 20.0, 0.0}, {20.0, 20.0, 0.0}, {20.0, 0.0, 0.0},
    });
    const TopoDS_Shape swept = sweep_shape(profile, path, false);
    assert(shape_has_solid(swept));
    assert(BRepCheck_Analyzer(swept).IsValid());
    const auto box = shape_bounds(swept);
    assert(box[3] - box[0] > 25.0);
    assert(box[4] - box[1] > 19.0);
    const auto middle_box = middle_curved_section_bounds(swept);
    assert(middle_box[4] - middle_box[1] > 8.5);
    assert(middle_box[4] - middle_box[1] < 9.5);
    assert(middle_box[5] - middle_box[2] > 8.5);
    assert(middle_box[5] - middle_box[2] < 9.5);
    const auto radii = circular_edge_radii(swept);
    assert(radii.size() >= 2);
    assert(std::all_of(radii.begin(), radii.end(), [](double radius) {
        return std::abs(radius - 4.5) < 1.0e-6;
    }));
    assert(shape_volume(swept) > 1500.0);
}

void given_oversized_linear_sweep_when_sections_exceed_bound_then_it_fails_before_loft() {
    std::vector<std::array<double, 3>> points;
    points.reserve(1025);
    for (int index = 0; index < 1025; ++index) {
        const double angle = static_cast<double>(index) * 0.001;
        points.push_back({100.0 * std::cos(angle), 100.0 * std::sin(angle), 0.0});
    }
    bool failed = false;
    try {
        (void)sweep_shape(make_circle_face(1.0), make_path_wire(points), false);
    } catch (const EvalError& error) {
        failed = std::string(error.what()).find("maximum 1024") != std::string::npos;
    }
    assert(failed);
}

std::string fingerprint(const TopoDS_Shape& shape) {
    std::ostringstream bytes;
    BinTools::Write(shape, bytes, Standard_False, Standard_False, BinTools_FormatVersion_CURRENT);
    return bytes.str();
}

void given_independent_ready_nodes_when_scheduled_then_order_release_budget_and_parity_hold() {
    const Plan plan = two_branch_plan();
    ExecutionContext serial;
    serial.worker_budget = 1;
    const auto serial_parts = evaluate_plan(plan, std::nullopt, nullptr, serial);
    assert(serial.peak_dag_concurrency == 1);
    assert(serial.released_slot_count >= 2);

    ExecutionContext parallel;
    parallel.worker_budget = 2;
    const auto parallel_parts = evaluate_plan(plan, std::nullopt, nullptr, parallel);
    assert(parallel.peak_dag_concurrency == 2);
    assert(parallel.peak_dag_concurrency <= parallel.worker_budget);
    assert(parallel.part_executed_command_ids.at("left") ==
           std::vector<std::string>({"left:1", "left:2", "left:3", "left:4"}));
    assert(parallel.part_executed_command_ids.at("right") ==
           std::vector<std::string>({"right:1", "right:2", "right:3", "right:4"}));
    assert(bounds(serial_parts) == bounds(parallel_parts));
    assert(std::abs(signed_volume(serial_parts) - signed_volume(parallel_parts)) < 1.0e-7);

    Command safe = command(1, "sphere", {number(1)});
    Command copied_boolean = command(2, "union", {ref(1), ref(1)});
    Command barrier = command(3, "fillet", {ref(2), number(1)});
    assert(command_has_proven_immutable_inputs(safe));
    assert(!command_has_proven_immutable_inputs(copied_boolean));
    assert(!command_has_proven_immutable_inputs(barrier));
}

void given_resolved_runner_plan_when_identity_is_built_then_only_semantics_and_native_runtime_enter() {
    ExecutionContext context;
    context.runner_binary_digest = "sha256:actual-runner-binary";

    const Part original = branch("original-part-id", 0);
    const Part replanned = same_semantics_with_new_transient_ids();
    assert(part_cache_key(original, context) == part_cache_key(replanned, context));

    Command canonical = command(7, "fillet", {number(-0.0), ref(1)});
    canonical.keywords = {
        keyword("radius", number(1.5)),
        selector_keyword("edges", "body:edge:top"),
    };
    const std::map<std::uint64_t, std::string> dependencies = {{1, "sha256:input"}};
    const std::string identity = command_cache_key(canonical, dependencies, context);

    Command reordered = canonical;
    reordered.output = 999;
    std::reverse(reordered.keywords.begin(), reordered.keywords.end());
    reordered.args[0] = number(0.0);
    assert(identity == command_cache_key(reordered, dependencies, context));

    Command changed_selector = canonical;
    changed_selector.keywords[1] = selector_keyword("edges", "body:edge:bottom");
    assert(identity != command_cache_key(changed_selector, dependencies, context));

    const std::map<std::uint64_t, std::string> changed_dependency = {{1, "sha256:changed-input"}};
    assert(identity != command_cache_key(canonical, changed_dependency, context));

    Command grouped_union = command(50, "union", {ref(1), ref(2), ref(3), ref(4)});
    const PartialBooleanGroupPlan right_group{
        "lid", 50, "decorated-dome", "union", {2, 3}, 1, 2};
    const std::map<std::uint64_t, std::string> group_dependencies = {
        {1, "left-a"}, {2, "left-b"}, {3, "right-a"}, {4, "right-b"}};
    const std::string group_identity = partial_boolean_group_cache_key(
        grouped_union, right_group, group_dependencies, context);
    grouped_union.output = 999;
    auto changed_left_group = group_dependencies;
    changed_left_group[1] = "changed-left-a";
    assert(group_identity == partial_boolean_group_cache_key(
        grouped_union, right_group, changed_left_group, context));
    auto changed_right_group = group_dependencies;
    changed_right_group[3] = "changed-right-a";
    assert(group_identity != partial_boolean_group_cache_key(
        grouped_union, right_group, changed_right_group, context));

    ExecutionContext changed_runtime;
    changed_runtime.runner_binary_digest = "sha256:changed-runner-binary";
    assert(identity != command_cache_key(canonical, dependencies, changed_runtime));
}

void given_bad_ready_node_when_evaluated_then_failure_stops_publication() {
    Plan bad = two_branch_plan();
    bad.parts[0].commands.back() = command(4, "unsupported-native-op", {ref(3)});
    ExecutionContext context;
    context.worker_budget = 2;
    bool failed = false;
    try {
        (void)evaluate_plan(bad, std::nullopt, nullptr, context);
    } catch (const EvalError&) {
        failed = true;
    }
    assert(failed);
}

void given_boolean_work_when_leased_then_outer_plus_nested_never_exceeds_budget() {
    ExecutionContext singleton;
    singleton.worker_budget = 8;
    singleton.active_dag_nodes = 1;
    {
        BooleanParallelLease lease(singleton);
        assert(lease.runs_parallel());
        assert(lease.nested_units() == 5);
    }
    assert(singleton.nested_kernel_units_in_use == 0);
    assert(singleton.parallel_boolean_count == 1);
    assert(singleton.max_nested_kernel_lease == 5);
    assert(singleton.peak_total_allocated_cpu_units == 6);

    ExecutionContext competing;
    competing.worker_budget = 8;
    competing.active_dag_nodes = 2;
    {
        BooleanParallelLease first(competing);
        BooleanParallelLease second(competing);
        assert(first.runs_parallel());
        assert(second.runs_parallel());
        assert(first.nested_units() == 3);
        assert(second.nested_units() == 3);
    }
    assert(competing.parallel_boolean_count == 2);
    assert(competing.peak_total_allocated_cpu_units == 8);

    ExecutionContext outer_only;
    outer_only.worker_budget = 8;
    outer_only.active_dag_nodes = 1;
    outer_only.parallel_policy = ParallelPolicy::OuterOnly;
    {
        BooleanParallelLease lease(outer_only);
        assert(!lease.runs_parallel());
    }
    assert(outer_only.serial_boolean_count == 1);
    assert(outer_only.peak_total_allocated_cpu_units == 1);
}

void given_boolean_commands_when_plan_is_evaluated_then_context_records_compact_timings() {
    Plan plan = two_branch_plan();
    ExecutionContext context;
    context.worker_budget = 1;
    (void)evaluate_plan(plan, std::nullopt, nullptr, context);
    assert(!context.command_timing_evidence.empty());
    assert(std::any_of(
        context.command_timing_evidence.begin(), context.command_timing_evidence.end(),
        [](const CommandTimingEvidence& evidence) {
            return evidence.op == "union" && evidence.elapsed_ms >= 0;
        }
    ));
}

void given_four_shared_boolean_operands_when_fused_privately_then_inputs_and_result_topology_hold() {
    const TopoDS_Shape first = BRepPrimAPI_MakeBox(10, 10, 10).Shape();
    const TopoDS_Shape second = translate_shape(first, 6, 0, 0);
    const TopoDS_Shape third = translate_shape(first, 0, 6, 0);
    const TopoDS_Shape fourth = translate_shape(first, 6, 6, 0);
    const std::vector<TopoDS_Shape> operands = {first, second, third, fourth};
    std::vector<std::string> before;
    for (const TopoDS_Shape& operand : operands) before.push_back(fingerprint(operand));

    ExecutionContext context;
    context.active_dag_nodes = 1;
    const TopoDS_Shape result = checked_boolean_shapes<BRepAlgoAPI_Fuse>(
        {private_boolean_operand(operands[0])},
        {private_boolean_operand(operands[1]), private_boolean_operand(operands[2]),
         private_boolean_operand(operands[3])},
        "union", context);

    assert(BRepCheck_Analyzer(result).IsValid());
    GProp_GProps props;
    BRepGProp::VolumeProperties(result, props);
    assert(std::abs(props.Mass() - 2560.0) < 1.0e-7);
    const std::vector<ShapeRecord> result_part = {{"result", "result", ShapeRecord::Kind::Shape, result, {}}};
    const std::array<double, 6> expected_bounds = {0, 0, 0, 16, 16, 10};
    const std::array<double, 6> actual_bounds = bounds(result_part);
    for (std::size_t index = 0; index < actual_bounds.size(); ++index) {
        assert(std::abs(actual_bounds[index] - expected_bounds[index]) < 1.0e-6);
    }
    std::size_t solids = 0;
    for (TopExp_Explorer explorer(result, TopAbs_SOLID); explorer.More(); explorer.Next()) ++solids;
    assert(solids == 1);
    for (std::size_t index = 0; index < operands.size(); ++index) {
        assert(fingerprint(operands[index]) == before[index]);
    }
    assert(boolean_inputs_are_valid_solids(operands));
}

void given_four_operands_when_one_pave_filler_materializes_full_and_subset_fuses_then_parity_holds() {
    const TopoDS_Shape first = BRepPrimAPI_MakeBox(10, 10, 10).Shape();
    const TopoDS_Shape second = translate_shape(first, 6, 0, 0);
    const TopoDS_Shape third = translate_shape(first, 0, 6, 0);
    const TopoDS_Shape fourth = translate_shape(first, 6, 6, 0);
    const std::vector<TopoDS_Shape> operands = {first, second, third, fourth};
    std::vector<std::string> before;
    TopTools_ListOfShape prepared;
    std::vector<TopoDS_Shape> prepared_shapes;
    for (const TopoDS_Shape& operand : operands) {
        before.push_back(fingerprint(operand));
        prepared_shapes.push_back(private_boolean_operand(operand));
        prepared.Append(prepared_shapes.back());
    }

    BOPAlgo_PaveFiller filler;
    filler.SetArguments(prepared);
    filler.SetFuzzyValue(1.0e-5);
    filler.SetRunParallel(Standard_False);
    std::uint32_t intersection_perform_count = 0;
    filler.Perform();
    ++intersection_perform_count;
    assert(!filler.HasErrors());

    const auto materialize_fuse = [&filler](const TopoDS_Shape& object,
                                            const TopTools_ListOfShape& tools) {
        BOPAlgo_Builder builder;
        builder.SetArguments(filler.Arguments());
        builder.PerformWithFiller(filler);
        assert(!builder.HasErrors());
        TopTools_ListOfShape objects;
        objects.Append(object);
        builder.BuildBOP(objects, tools, BOPAlgo_FUSE, Message_ProgressRange());
        assert(!builder.HasErrors());
        return builder.Shape();
    };

    TopTools_ListOfShape full_tools;
    full_tools.Append(prepared_shapes[1]);
    full_tools.Append(prepared_shapes[2]);
    full_tools.Append(prepared_shapes[3]);
    const TopoDS_Shape full = materialize_fuse(prepared_shapes[0], full_tools);

    TopTools_ListOfShape subset_tools;
    subset_tools.Append(prepared_shapes[3]);
    const TopoDS_Shape subset = materialize_fuse(prepared_shapes[2], subset_tools);
    assert(BRepCheck_Analyzer(subset).IsValid());

    ExecutionContext baseline_context;
    const TopoDS_Shape baseline = fuse_shapes(operands, baseline_context);
    assert(BRepCheck_Analyzer(full).IsValid());
    const std::vector<ShapeRecord> full_part = {{"full", "full", ShapeRecord::Kind::Shape, full, {}}};
    const std::vector<ShapeRecord> baseline_part = {{"baseline", "baseline", ShapeRecord::Kind::Shape, baseline, {}}};
    assert(bounds(full_part) == bounds(baseline_part));
    assert(std::abs(signed_volume(full_part) - signed_volume(baseline_part)) < 1.0e-7);
    ExecutionContext subset_baseline_context;
    const TopoDS_Shape subset_baseline = fuse_shapes(
        std::vector<TopoDS_Shape>{operands[2], operands[3]}, subset_baseline_context);
    const std::vector<ShapeRecord> subset_part = {{"subset", "subset", ShapeRecord::Kind::Shape, subset, {}}};
    const std::vector<ShapeRecord> subset_baseline_part = {
        {"subset-baseline", "subset-baseline", ShapeRecord::Kind::Shape, subset_baseline, {}}};
    assert(bounds(subset_part) == bounds(subset_baseline_part));
    assert(std::abs(signed_volume(subset_part) - signed_volume(subset_baseline_part)) < 1.0e-7);
    assert(intersection_perform_count == 1);
    for (std::size_t index = 0; index < operands.size(); ++index) {
        assert(fingerprint(operands[index]) == before[index]);
    }
}

void given_level_b_cache_when_root_changes_then_hit_prunes_dependencies_and_corruption_recomputes() {
    const fs::path root = fs::temp_directory_path() / "ecky-direct-occt-native-cache-test";
    fs::remove_all(root);
    const Plan cold = [] {
        Plan plan = two_branch_plan(0);
        plan.parts.resize(1);
        return plan;
    }();
    ExecutionContext cold_context;
    cold_context.worker_budget = 2;
    cold_context.runner_binary_digest = "sha256:native-test";
    {
        ecky::RenderCacheTransaction transaction(root);
        (void)evaluate_plan(cold, root, &transaction, cold_context);
        transaction.commit();
    }
    fs::remove_all(root / "parts");

    Plan changed = cold;
    changed.parts[0].commands.back().args[0] = number(11);
    ExecutionContext hit_context;
    hit_context.worker_budget = 2;
    hit_context.runner_binary_digest = "sha256:native-test";
    {
        ecky::RenderCacheTransaction transaction(root);
        (void)evaluate_plan(changed, root, &transaction, hit_context);
        transaction.commit();
    }
    assert(hit_context.command_cache_evidence.size() == 1);
    assert(hit_context.command_cache_evidence.front().cache_hit);
    assert(hit_context.part_executed_command_ids.at("left") ==
           std::vector<std::string>({"left:4"}));

    fs::remove_all(root / "parts");
    for (const fs::directory_entry& entry : fs::directory_iterator(root / "commands")) {
        if (entry.path().extension() == ".brepbin") {
            std::ofstream corrupt(entry.path(), std::ios::binary | std::ios::trunc);
            corrupt << "corrupt";
        }
    }
    ExecutionContext corrupt_context;
    corrupt_context.worker_budget = 2;
    corrupt_context.runner_binary_digest = "sha256:native-test";
    {
        ecky::RenderCacheTransaction transaction(root);
        (void)evaluate_plan(changed, root, &transaction, corrupt_context);
        transaction.commit();
    }
    assert(corrupt_context.cache_rejection_count >= 1);
    assert(corrupt_context.part_executed_command_ids.at("left").size() == 4);
    fs::remove_all(root);
}

void given_localized_edit_when_other_part_cache_is_clean_then_zero_clean_commands_and_topology_hold() {
    const fs::path root = fs::temp_directory_path() / "ecky-direct-occt-native-localized-test";
    fs::remove_all(root);
    const Plan cold = two_branch_plan();
    ExecutionContext cold_context;
    cold_context.worker_budget = 2;
    cold_context.runner_binary_digest = "sha256:native-test";
    std::vector<ShapeRecord> cold_parts;
    {
        ecky::RenderCacheTransaction transaction(root);
        cold_parts = evaluate_plan(cold, root, &transaction, cold_context);
        transaction.commit();
    }
    Plan changed = cold;
    changed.parts[1].commands.back().args[0] = number(41);
    ExecutionContext warm_context;
    warm_context.worker_budget = 2;
    warm_context.runner_binary_digest = "sha256:native-test";
    std::vector<ShapeRecord> warm_parts;
    {
        ecky::RenderCacheTransaction transaction(root);
        warm_parts = evaluate_plan(changed, root, &transaction, warm_context);
        transaction.commit();
    }
    assert(warm_context.part_cache_hits.at("left"));
    assert(!warm_context.part_cache_hits.at("right"));
    assert(warm_context.part_executed_commands.find("left") ==
           warm_context.part_executed_commands.end());
    // Right root changed, but its admitted Boolean remains a Level B hit.
    assert(warm_context.part_executed_commands.at("right") == 1);
    const std::vector<ShapeRecord> cold_left = {cold_parts.front()};
    const std::vector<ShapeRecord> warm_left = {warm_parts.front()};
    assert(bounds(cold_left) == bounds(warm_left));
    assert(std::abs(signed_volume(cold_left) - signed_volume(warm_left)) < 1.0e-7);
    fs::remove_all(root);
}

void given_render_failure_when_cache_staged_then_transaction_publishes_zero_entries() {
    const fs::path root = fs::temp_directory_path() / "ecky-direct-occt-native-cache-abort-test";
    fs::remove_all(root);
    Plan bad = two_branch_plan();
    bad.parts.resize(1);
    bad.parts[0].commands.push_back(command(5, "unsupported-native-op", {ref(4)}));
    bad.parts[0].root = 5;
    ExecutionContext context;
    context.worker_budget = 2;
    context.runner_binary_digest = "sha256:native-test";
    bool failed = false;
    try {
        ecky::RenderCacheTransaction transaction(root);
        (void)evaluate_plan(bad, root, &transaction, context);
        transaction.commit();
    } catch (const EvalError&) {
        failed = true;
    }
    assert(failed);
    assert(!fs::exists(root / "commands"));
    assert(!fs::exists(root / "parts"));
    fs::remove_all(root);
}

Plan partial_union_plan(double first_width) {
    Plan plan;
    plan.schema_version = 1;
    plan.plan_id = "partial-union-test";
    Part part;
    part.part_id = "lid";
    part.label = "lid";
    part.root = 9;
    part.commands = {
        command(1, "box", {number(first_width), number(10), number(10)}),
        command(2, "box", {number(10), number(10), number(10)}),
        command(3, "box", {number(10), number(10), number(10)}),
        command(4, "box", {number(10), number(10), number(10)}),
        command(5, "translate", {number(6), number(0), number(0), ref(2)}),
        command(6, "translate", {number(0), number(6), number(0), ref(3)}),
        command(7, "translate", {number(6), number(6), number(0), ref(4)}),
        command(9, "union", {ref(1), ref(5), ref(6), ref(7)}),
    };
    plan.parts = {part};
    plan.partial_boolean_groups = {
        {"lid", 9, "structural-pair", "union", {0, 1}, 0, 2},
        {"lid", 9, "decorated-dome", "union", {2, 3}, 1, 2},
    };
    return plan;
}

Plan hybrid_partial_union_plan(double first_width) {
    Plan plan;
    plan.schema_version = 1;
    plan.plan_id = "hybrid-partial-union-test";
    Part part;
    part.part_id = "lid";
    part.label = "lid";
    part.root = 9;
    part.representation = GeometryRepresentation::MeshDomain;
    const std::vector<Arg> vertices = {
        point3(0, 0, 0), point3(4, 0, 0), point3(4, 4, 0), point3(0, 4, 0),
        point3(0, 0, 4), point3(4, 0, 4), point3(4, 4, 4), point3(0, 4, 4),
    };
    const std::vector<Arg> triangles = {
        list({number(0), number(2), number(1)}), list({number(0), number(3), number(2)}),
        list({number(4), number(5), number(6)}), list({number(4), number(6), number(7)}),
        list({number(0), number(1), number(5)}), list({number(0), number(5), number(4)}),
        list({number(1), number(2), number(6)}), list({number(1), number(6), number(5)}),
        list({number(2), number(3), number(7)}), list({number(2), number(7), number(6)}),
        list({number(3), number(0), number(4)}), list({number(3), number(4), number(7)}),
    };
    part.commands = {
        command(1, "box", {number(first_width), number(10), number(4)}),
        command(2, "box", {number(10), number(10), number(4)}),
        command(3, "box", {number(6), number(6), number(4)}),
        command(4, "import-indexed-mesh", {list(vertices), list(triangles), text_arg("sha256:cube")}),
        command(5, "translate", {number(5), number(0), number(0), ref(2)}),
        command(6, "translate", {number(2), number(2), number(0), ref(3)}),
        command(7, "translate", {number(3), number(3), number(0), ref(4)}),
        command(9, "union", {ref(1), ref(5), ref(6), ref(7)}),
    };
    plan.parts = {part};
    PartialBooleanGroupPlan structural{
        "lid", 9, "structural-pair", "union", {0, 1}, 0, 2};
    structural.representation = GeometryRepresentation::AnalyticBrep;
    PartialBooleanGroupPlan decorated{
        "lid", 9, "decorated-dome", "union", {2, 3}, 1, 2};
    decorated.representation = GeometryRepresentation::MeshDomain;
    plan.partial_boolean_groups = {structural, decorated};
    return plan;
}

Plan threaded_body_mesh_closure_plan() {
    Plan plan;
    plan.schema_version = 1;
    plan.plan_id = "threaded-body-mesh-closure-test";
    Part part;
    part.part_id = "threaded-body";
    part.label = "threaded body";
    part.root = 5;
    part.representation = GeometryRepresentation::MeshDomain;
    part.commands = {
        command(1, "box", {number(20), number(20), number(8)}),
        command(2, "cylinder", {number(8), number(10)}),
        command(3, "union", {ref(1), ref(2)}),
        command(4, "cylinder", {number(4), number(12)}),
        command(5, "difference", {ref(3), ref(4)}),
    };
    plan.parts = {part};
    return plan;
}

void given_mesh_domain_part_when_brep_operands_reach_boolean_then_closure_stays_mesh() {
    ExecutionContext context;
    context.worker_budget = 1;
    const auto parts = evaluate_plan(
        threaded_body_mesh_closure_plan(), std::nullopt, nullptr, context);
    assert(parts.size() == 1);
    assert(parts[0].kind == ShapeRecord::Kind::Manifold);
    assert(context.mesh_boolean_count == 2);
    assert(context.serial_boolean_count == 0);
    const TopoDS_Shape tessellated = tessellated_step_shape_from_manifold(parts[0].manifold);
    assert(!tessellated.IsNull());
    assert(tessellated.ShapeType() == TopAbs_FACE);
    TopLoc_Location tessellated_location;
    assert(!BRep_Tool::Triangulation(
        TopoDS::Face(tessellated), tessellated_location).IsNull());
}

void given_hybrid_lid_when_cached_and_exported_then_mesh_closure_reuses_and_step_is_faceted() {
    const fs::path root = fs::temp_directory_path() / "ecky-direct-occt-hybrid-lid-test";
    fs::remove_all(root);
    ExecutionContext cold_context;
    cold_context.worker_budget = 1;
    cold_context.runner_binary_digest = "sha256:native-test";
    std::vector<ShapeRecord> cold_parts;
    {
        ecky::RenderCacheTransaction transaction(root);
        cold_parts = evaluate_plan(
            hybrid_partial_union_plan(10), root, &transaction, cold_context);
        transaction.commit();
    }
    assert(cold_parts.size() == 1);
    assert(cold_parts[0].kind == ShapeRecord::Kind::Manifold);
    assert(fs::directory_iterator(root / "parts") != fs::directory_iterator());
    assert(std::any_of(
        fs::directory_iterator(root / "parts"), fs::directory_iterator(),
        [](const fs::directory_entry& entry) { return entry.path().extension() == ".meshbin"; }));

    const TopoDS_Shape tessellated = tessellated_step_shape_from_manifold(cold_parts[0].manifold);
    assert(!tessellated.IsNull());
    assert(tessellated.ShapeType() == TopAbs_FACE);
    TopLoc_Location tessellated_location;
    assert(!BRep_Tool::Triangulation(
        TopoDS::Face(tessellated), tessellated_location).IsNull());

    ExecutionContext identical_context;
    identical_context.worker_budget = 1;
    identical_context.runner_binary_digest = "sha256:native-test";
    {
        ecky::RenderCacheTransaction transaction(root);
        const auto identical = evaluate_plan(
            hybrid_partial_union_plan(10), root, &transaction, identical_context);
        transaction.commit();
        assert(identical[0].kind == ShapeRecord::Kind::Manifold);
    }
    assert(identical_context.part_cache_hits.at("lid"));
    assert(identical_context.part_executed_commands.find("lid") ==
           identical_context.part_executed_commands.end());

    ExecutionContext thread_context;
    thread_context.worker_budget = 1;
    thread_context.runner_binary_digest = "sha256:native-test";
    {
        ecky::RenderCacheTransaction transaction(root);
        const auto changed = evaluate_plan(
            hybrid_partial_union_plan(11), root, &transaction, thread_context);
        transaction.commit();
        assert(changed[0].kind == ShapeRecord::Kind::Manifold);
    }
    const auto decorated = std::find_if(
        thread_context.partial_boolean_group_evidence.begin(),
        thread_context.partial_boolean_group_evidence.end(),
        [](const PartialBooleanGroupEvidence& evidence) {
            return evidence.key == "decorated-dome";
        });
    assert(decorated != thread_context.partial_boolean_group_evidence.end());
    assert(decorated->cache_hit);
    assert(decorated->recompute_count == 0);
    fs::remove_all(root);
}

void given_partial_union_cache_when_one_half_changes_then_other_half_hits_without_four_way_fill() {
    const fs::path root = fs::temp_directory_path() / "ecky-direct-occt-partial-union-cache-test";
    fs::remove_all(root);
    ExecutionContext cold_context;
    cold_context.worker_budget = 1;
    cold_context.runner_binary_digest = "sha256:native-test";
    {
        ecky::RenderCacheTransaction transaction(root);
        (void)evaluate_plan(partial_union_plan(10), root, &transaction, cold_context);
        transaction.commit();
    }
    assert(cold_context.partial_boolean_cache_miss_count == 2);
    assert(cold_context.partial_boolean_cache_write_count == 2);
    assert(cold_context.four_way_intersection_count == 1);
    fs::remove_all(root / "parts");
    fs::remove_all(root / "commands");

    ExecutionContext warm_context;
    warm_context.worker_budget = 1;
    warm_context.runner_binary_digest = "sha256:native-test";
    {
        ecky::RenderCacheTransaction transaction(root);
        (void)evaluate_plan(partial_union_plan(11), root, &transaction, warm_context);
        transaction.commit();
    }
    assert(warm_context.partial_boolean_cache_hit_count == 1);
    assert(warm_context.partial_boolean_cache_miss_count == 1);
    assert(warm_context.partial_boolean_cache_write_count == 1);
    assert(warm_context.four_way_intersection_count == 0);
    const auto decorated = std::find_if(
        warm_context.partial_boolean_group_evidence.begin(),
        warm_context.partial_boolean_group_evidence.end(),
        [](const PartialBooleanGroupEvidence& evidence) {
            return evidence.key == "decorated-dome";
        });
    assert(decorated != warm_context.partial_boolean_group_evidence.end());
    assert(decorated->cache_hit);
    assert(decorated->recompute_count == 0);
    const auto& executed = warm_context.part_executed_command_ids.at("lid");
    assert(std::find(executed.begin(), executed.end(), "lid:6") == executed.end());
    assert(std::find(executed.begin(), executed.end(), "lid:7") == executed.end());
    fs::remove_all(root);
}

void given_outer_only_policy_when_grouped_union_executes_then_authored_nary_path_stays_baseline() {
    const fs::path root =
        fs::temp_directory_path() / "ecky-direct-occt-outer-only-union-test";
    fs::remove_all(root);
    ExecutionContext context;
    context.worker_budget = 8;
    context.parallel_policy = ParallelPolicy::OuterOnly;
    context.runner_binary_digest = "sha256:native-test";
    {
        ecky::RenderCacheTransaction transaction(root);
        (void)evaluate_plan(partial_union_plan(10), root, &transaction, context);
        transaction.commit();
    }
    assert(context.partial_boolean_cache_hit_count == 0);
    assert(context.partial_boolean_cache_miss_count == 0);
    assert(context.partial_boolean_cache_write_count == 0);
    assert(context.parallel_boolean_count == 0);
    assert(context.serial_boolean_count >= 1);
    fs::remove_all(root);
}

void given_partial_union_side_outputs_when_render_fails_then_none_publish_and_corruption_recomputes() {
    const fs::path failed_root = fs::temp_directory_path() / "ecky-direct-occt-partial-union-abort-test";
    fs::remove_all(failed_root);
    Plan bad = partial_union_plan(10);
    bad.parts[0].commands.push_back(command(10, "unsupported-native-op", {ref(9)}));
    bad.parts[0].root = 10;
    ExecutionContext failed_context;
    failed_context.worker_budget = 1;
    failed_context.runner_binary_digest = "sha256:native-test";
    bool failed = false;
    try {
        ecky::RenderCacheTransaction transaction(failed_root);
        (void)evaluate_plan(bad, failed_root, &transaction, failed_context);
        transaction.commit();
    } catch (const EvalError&) {
        failed = true;
    }
    assert(failed);
    assert(!fs::exists(failed_root / "partial-booleans"));
    fs::remove_all(failed_root);

    const fs::path corrupt_root = fs::temp_directory_path() / "ecky-direct-occt-partial-union-corrupt-test";
    fs::remove_all(corrupt_root);
    ExecutionContext cold_context;
    cold_context.worker_budget = 1;
    cold_context.runner_binary_digest = "sha256:native-test";
    {
        ecky::RenderCacheTransaction transaction(corrupt_root);
        (void)evaluate_plan(partial_union_plan(10), corrupt_root, &transaction, cold_context);
        transaction.commit();
    }
    fs::remove_all(corrupt_root / "parts");
    fs::remove_all(corrupt_root / "commands");
    const fs::path partial_dir = corrupt_root / "partial-booleans";
    const fs::path artifact = std::find_if(
        fs::directory_iterator(partial_dir), fs::directory_iterator(),
        [](const fs::directory_entry& entry) { return entry.path().extension() == ".brepbin"; })
        ->path();
    std::ofstream(artifact, std::ios::binary | std::ios::trunc) << "corrupt";

    ExecutionContext repair_context;
    repair_context.worker_budget = 1;
    repair_context.runner_binary_digest = "sha256:native-test";
    {
        ecky::RenderCacheTransaction transaction(corrupt_root);
        (void)evaluate_plan(partial_union_plan(10), corrupt_root, &transaction, repair_context);
        transaction.commit();
    }
    assert(repair_context.cache_rejection_count >= 1);
    assert(repair_context.partial_boolean_cache_hit_count == 1);
    assert(repair_context.partial_boolean_cache_miss_count == 1);
    assert(repair_context.partial_boolean_cache_write_count == 1);
    assert(repair_context.four_way_intersection_count == 0);
    fs::remove_all(corrupt_root);
}

void given_boolean_cutter_when_face_is_generated_then_authored_support_surface_survives() {
    const TopoDS_Shape blank =
        BRepPrimAPI_MakeBox(gp_Pnt(-8, -8, -5), 16, 16, 10).Shape();
    const TopoDS_Shape cutter = BRepPrimAPI_MakeCylinder(
        gp_Ax2(gp_Pnt(0, 0, -10), gp_Dir(0, 0, 1)), 3, 20).Shape();
    const TopoDS_Shape result = BRepAlgoAPI_Cut(blank, cutter).Shape();
    BRepBuilderAPI_Copy copied_result(result, Standard_False, Standard_False);
    const TopoDS_Shape topology_copy = copied_result.Shape();

    bool matched_generated_cylindrical_face = false;
    for (TopExp_Explorer result_faces(topology_copy, TopAbs_FACE); result_faces.More(); result_faces.Next()) {
        const TopoDS_Face result_face = TopoDS::Face(result_faces.Current());
        if (BRepAdaptor_Surface(result_face).GetType() != GeomAbs_Cylinder) continue;
        for (TopExp_Explorer cutter_faces(cutter, TopAbs_FACE); cutter_faces.More(); cutter_faces.Next()) {
            const TopoDS_Face cutter_face = TopoDS::Face(cutter_faces.Current());
            if (faces_share_support_surface(result_face, cutter_face)) {
                matched_generated_cylindrical_face = true;
                break;
            }
        }
    }
    assert(matched_generated_cylindrical_face);
}

void given_fused_capsule_cutter_when_cut_repeats_then_authored_faces_survive() {
    const TopoDS_Shape blank =
        BRepPrimAPI_MakeBox(gp_Pnt(-20, 0, -40), 40, 32, 80).Shape();
    const TopoDS_Shape lower_end = BRepPrimAPI_MakeCylinder(
        gp_Ax2(gp_Pnt(0, -10, -2.25), gp_Dir(0, 1, 0)), 2.75, 50).Shape();
    const TopoDS_Shape upper_end = BRepPrimAPI_MakeCylinder(
        gp_Ax2(gp_Pnt(0, -10, 2.25), gp_Dir(0, 1, 0)), 2.75, 50).Shape();
    const TopoDS_Shape bridge =
        BRepPrimAPI_MakeBox(gp_Pnt(-2.75, -10, -2.25), 5.5, 50, 4.5).Shape();
    const TopoDS_Shape ends = BRepAlgoAPI_Fuse(lower_end, upper_end).Shape();
    const TopoDS_Shape capsule = BRepAlgoAPI_Fuse(ends, bridge).Shape();
    const TopoDS_Shape first_cut = BRepAlgoAPI_Cut(blank, capsule).Shape();
    const TopoDS_Shape attached = BRepAlgoAPI_Fuse(
        first_cut,
        BRepPrimAPI_MakeBox(gp_Pnt(-4, 27, -30), 8, 8, 60).Shape()).Shape();
    const TopoDS_Shape repeated_cut = BRepAlgoAPI_Cut(attached, capsule).Shape();
    BRepBuilderAPI_Copy copied_result(repeated_cut, Standard_False, Standard_False);
    const TopoDS_Shape topology_copy = copied_result.Shape();

    std::size_t matched_faces = 0;
    for (TopExp_Explorer result_faces(topology_copy, TopAbs_FACE); result_faces.More(); result_faces.Next()) {
        const TopoDS_Face result_face = TopoDS::Face(result_faces.Current());
        bool matched = false;
        for (TopExp_Explorer cutter_faces(capsule, TopAbs_FACE); cutter_faces.More(); cutter_faces.Next()) {
            if (faces_share_support_surface(
                    result_face, TopoDS::Face(cutter_faces.Current()))) {
                matched = true;
                break;
            }
        }
        if (matched) ++matched_faces;
    }
    assert(matched_faces >= 3);
}

void given_annular_profile_when_offset_positive_or_negative_then_both_boundaries_move_and_hole_survives() {
    auto annular_face = []() {
        const gp_Ax2 axis(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1));
        const TopoDS_Wire outer = BRepBuilderAPI_MakeWire(
            BRepBuilderAPI_MakeEdge(gp_Circ(axis, 10.0)).Edge()).Wire();
        const TopoDS_Wire hole = BRepBuilderAPI_MakeWire(
            BRepBuilderAPI_MakeEdge(gp_Circ(axis, 4.0)).Edge()).Wire();
        BRepBuilderAPI_MakeFace builder(outer);
        builder.Add(hole);
        assert(builder.IsDone());
        return builder.Face();
    };
    auto assert_offset = [&](double amount, double outer_radius, double hole_radius) {
        const TopoDS_Shape result = offset_shape(annular_face(), amount);
        assert(result.ShapeType() == TopAbs_FACE);
        assert(BRepCheck_Analyzer(result).IsValid());
        TopTools_IndexedMapOfShape wires;
        TopExp::MapShapes(result, TopAbs_WIRE, wires);
        assert(wires.Extent() == 2);

        std::vector<double> radii;
        for (TopExp_Explorer edges(result, TopAbs_EDGE); edges.More(); edges.Next()) {
            const BRepAdaptor_Curve curve(TopoDS::Edge(edges.Current()));
            if (curve.GetType() == GeomAbs_Circle) radii.push_back(curve.Circle().Radius());
        }
        assert(radii.size() == 2);
        assert(std::any_of(radii.begin(), radii.end(), [&](double radius) {
            return std::abs(radius - outer_radius) < 1.0e-6;
        }));
        if (!std::any_of(radii.begin(), radii.end(), [&](double radius) {
                return std::abs(radius - hole_radius) < 1.0e-6;
            })) {
            std::fprintf(stderr, "offset %.1f expected hole radius %.1f; found:", amount, hole_radius);
            for (double radius : radii) std::fprintf(stderr, " %.6f", radius);
            std::fprintf(stderr, "\n");
            std::abort();
        }

        GProp_GProps properties;
        BRepGProp::SurfaceProperties(result, properties);
        const double expected_area = M_PI * (outer_radius * outer_radius - hole_radius * hole_radius);
        assert(std::abs(properties.Mass() - expected_area) < 1.0e-5);
    };
    assert_offset(1.0, 11.0, 3.0);
    assert_offset(-1.0, 9.0, 5.0);
}

void given_exact_drawing_projection_when_step_has_surfaced_loose_face_then_retains_all_geometry() {
    const fs::path root = fs::temp_directory_path() /
        ("ecky-direct-occt-loose-face-" + std::to_string(
            std::chrono::steady_clock::now().time_since_epoch().count()));
    fs::create_directories(root);
    const TopoDS_Shape solid = BRepPrimAPI_MakeBox(gp_Pnt(0, 0, 0), 10, 8, 6).Shape();
    const TopoDS_Face loose_face = BRepBuilderAPI_MakeFace(
        gp_Pln(gp_Pnt(20, 0, 10), gp_Dir(0, 0, 1)), 0, 7, 0, 5).Face();
    assert(BRepCheck_Analyzer(solid).IsValid());
    assert(BRepCheck_Analyzer(loose_face).IsValid());
    BRep_Builder builder;
    TopoDS_Compound source;
    builder.MakeCompound(source);
    builder.Add(source, solid);
    builder.Add(source, loose_face);
    const fs::path source_step = root / "mixed-solid-and-surface.step";
    write_step_file(source_step, {source});

    const ProfileSource prepared = load_profile_source(source_step, true);
    std::size_t solid_count = 0;
    std::size_t face_count = 0;
    for (TopExp_Explorer explorer(prepared.shape, TopAbs_SOLID); explorer.More(); explorer.Next()) ++solid_count;
    for (TopExp_Explorer explorer(prepared.shape, TopAbs_FACE); explorer.More(); explorer.Next()) ++face_count;
    assert(solid_count == 1);
    assert(face_count == 7);
    assert(prepared.warnings.size() == 1);
    assert(prepared.warnings.front().find("Included 1 valid surfaced loose STEP face") != std::string::npos);

    bool strict_profile_rejected_loose_face = false;
    try {
        (void)load_profile_source(source_step, false);
    } catch (const EvalError&) {
        strict_profile_rejected_loose_face = true;
    }
    assert(strict_profile_rejected_loose_face);

    const fs::path output_dir = root / "front-drawing";
    project_exact_drawing(ProfileDrawingRequest{source_step, "front", "allEdges", 0.01}, output_dir);
    std::ifstream report_file(output_dir / "display-edges.json");
    const std::string report(std::istreambuf_iterator<char>(report_file), {});
    assert(report.find("Included 1 valid surfaced loose STEP face") != std::string::npos);
    STEPControl_Reader result_reader;
    assert(result_reader.ReadFile((output_dir / "projection.step").string().c_str()) == IFSelect_RetDone);
    assert(result_reader.TransferRoots() > 0);
    TopTools_IndexedMapOfShape result_edges;
    TopExp::MapShapes(result_reader.OneShape(), TopAbs_EDGE, result_edges);
    assert(result_edges.Extent() >= 6);

    const fs::path face_only_step = root / "loose-surfaced-face-only.step";
    write_step_file(face_only_step, {loose_face});
    const ProfileSource face_only_source = load_profile_source(face_only_step, true);
    std::size_t face_only_solid_count = 0;
    std::size_t face_only_face_count = 0;
    for (TopExp_Explorer explorer(face_only_source.shape, TopAbs_SOLID); explorer.More(); explorer.Next()) {
        ++face_only_solid_count;
    }
    for (TopExp_Explorer explorer(face_only_source.shape, TopAbs_FACE); explorer.More(); explorer.Next()) {
        ++face_only_face_count;
    }
    assert(face_only_solid_count == 0);
    assert(face_only_face_count == 1);
    bool strict_profile_rejected_face_only_source = false;
    try {
        (void)load_profile_source(face_only_step, false);
    } catch (const EvalError&) {
        strict_profile_rejected_face_only_source = true;
    }
    assert(strict_profile_rejected_face_only_source);

    const fs::path face_only_output = root / "face-only-drawing";
    project_exact_drawing(
        ProfileDrawingRequest{face_only_step, "top", "allEdges", 0.01}, face_only_output);
    std::ifstream face_only_report_file(face_only_output / "display-edges.json");
    const std::string face_only_report(std::istreambuf_iterator<char>(face_only_report_file), {});
    assert(face_only_report.find("\"kind\":\"line\"") != std::string::npos ||
           face_only_report.find("\"displayEdges\":[[") != std::string::npos);
    STEPControl_Reader face_only_reader;
    assert(face_only_reader.ReadFile((face_only_output / "projection.step").string().c_str()) == IFSelect_RetDone);
    assert(face_only_reader.TransferRoots() > 0);
    TopTools_IndexedMapOfShape face_only_edges;
    TopExp::MapShapes(face_only_reader.OneShape(), TopAbs_EDGE, face_only_edges);
    assert(face_only_edges.Extent() >= 4);
    fs::remove_all(root);
}

void given_native_profile_derivation_when_sectioned_or_projected_then_exact_loops_respect_material_occupancy() {
    const fs::path root = fs::temp_directory_path() /
        ("ecky-direct-occt-profile-derive-" + std::to_string(
            std::chrono::steady_clock::now().time_since_epoch().count()));
    fs::create_directories(root);
    const auto read_step = [](const fs::path& path) {
        STEPControl_Reader reader;
        assert(reader.ReadFile(path.string().c_str()) == IFSelect_RetDone);
        assert(reader.TransferRoots() > 0);
        return reader.OneShape();
    };
    const auto loop_report = [&](const fs::path& directory) {
        std::ifstream file(directory / "display-loops.json");
        return std::string(std::istreambuf_iterator<char>(file), std::istreambuf_iterator<char>());
    };
    const auto role_count = [](const std::string& report, const std::string& role) {
        const std::string needle = "\"role\":\"" + role + "\"";
        std::size_t count = 0;
        std::size_t position = 0;
        while ((position = report.find(needle, position)) != std::string::npos) {
            ++count;
            position += needle.size();
        }
        return count;
    };
    const auto derive = [&](const fs::path& source, std::string kind, std::string plane_or_view,
                            double offset, const std::string& label) {
        ProfileDerivationRequest request;
        request.source_path = source;
        request.kind = std::move(kind);
        request.plane_or_view = std::move(plane_or_view);
        request.offset_mm = offset;
        request.tolerance_mm = 0.05;
        const fs::path output = root / label;
        derive_exact_profile(request, output);
        return output;
    };

    const gp_Ax2 axis(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1));
    const TopoDS_Shape outer = BRepPrimAPI_MakeCylinder(axis, 12.0, 8.0).Shape();
    const TopoDS_Shape inner = BRepPrimAPI_MakeCylinder(axis, 4.0, 8.0).Shape();
    BRepAlgoAPI_Cut ring_cut(outer, inner);
    ring_cut.Build();
    assert(ring_cut.IsDone() && BRepCheck_Analyzer(ring_cut.Shape()).IsValid());
    const fs::path ring_step = root / "annular-tube.step";
    write_step_file(ring_step, {ring_cut.Shape()});

    const fs::path drawing_projection = root / "drawing-projection-top";
    project_exact_drawing(ProfileDrawingRequest{ring_step, "top", "allEdges", 0.05}, drawing_projection);
    const std::string drawing_preview = [&]() {
        std::ifstream file(drawing_projection / "display-edges.json");
        return std::string(std::istreambuf_iterator<char>(file), std::istreambuf_iterator<char>());
    }();
    assert(drawing_preview.find("\"kind\":\"circle\"") != std::string::npos);
    assert(drawing_preview.find("\"radiusMm\":12") != std::string::npos);
    assert(drawing_preview.find("\"radiusMm\":4") != std::string::npos);
    const std::vector<double> drawing_radii = circular_edge_radii(
        read_step(drawing_projection / "projection.step"));
    assert(std::any_of(drawing_radii.begin(), drawing_radii.end(), [](double radius) {
        return std::abs(radius - 12.0) < 1.0e-6;
    }));
    assert(std::any_of(drawing_radii.begin(), drawing_radii.end(), [](double radius) {
        return std::abs(radius - 4.0) < 1.0e-6;
    }));
    const fs::path visible_drawing_projection = root / "drawing-visible-edges-top";
    project_exact_drawing(
        ProfileDrawingRequest{ring_step, "top", "visibleEdges", 0.05},
        visible_drawing_projection);
    const std::vector<double> visible_drawing_radii = circular_edge_radii(
        read_step(visible_drawing_projection / "projection.step"));
    assert(std::any_of(visible_drawing_radii.begin(), visible_drawing_radii.end(), [](double radius) {
        return std::abs(radius - 12.0) < 1.0e-6;
    }));
    assert(std::any_of(visible_drawing_radii.begin(), visible_drawing_radii.end(), [](double radius) {
        return std::abs(radius - 4.0) < 1.0e-6;
    }));

    auto ring_projection_solids = profile_projection_solids(ring_cut.Shape(), 1.0e-7);
    assert(profile_projection_ray_hits_solids(ring_projection_solids, 8.0, 0.0, 1.0e-7));
    assert(!profile_projection_ray_hits_solids(ring_projection_solids, 0.0, 0.0, 1.0e-7));
    assert(!profile_projection_ray_hits_solids(ring_projection_solids, 20.0, 0.0, 1.0e-7));

    const fs::path xy = derive(ring_step, "section", "xy", 3.0, "section-xy");
    const std::string xy_report = loop_report(xy);
    assert(role_count(xy_report, "outer") == 1);
    assert(role_count(xy_report, "hole") == 1);
    const TopoDS_Shape xy_profile = read_step(xy / "profile.step");
    const std::vector<double> xy_radii = circular_edge_radii(xy_profile);
    assert(std::any_of(xy_radii.begin(), xy_radii.end(), [](double radius) {
        return std::abs(radius - 12.0) < 1.0e-6;
    }));
    assert(std::any_of(xy_radii.begin(), xy_radii.end(), [](double radius) {
        return std::abs(radius - 4.0) < 1.0e-6;
    }));

    for (const std::string& plane : {"xz", "yz"}) {
        const fs::path output = derive(ring_step, "section", plane, 0.0, "section-" + plane);
        const std::string report = loop_report(output);
        assert(role_count(report, "outer") == 2);
        assert(role_count(report, "hole") == 0);
        const TopoDS_Shape profile = read_step(output / "profile.step");
        std::size_t face_count = 0;
        for (TopExp_Explorer faces(profile, TopAbs_FACE); faces.More(); faces.Next()) ++face_count;
        assert(face_count == 2);
    }

    const fs::path ring_projection = derive(ring_step, "projection", "top", 0.0, "projection-ring-top");
    const std::string ring_projection_report = loop_report(ring_projection);
    assert(role_count(ring_projection_report, "outer") == 1);
    assert(role_count(ring_projection_report, "hole") == 1);
    const std::vector<double> projected_radii = circular_edge_radii(
        read_step(ring_projection / "profile.step"));
    assert(std::any_of(projected_radii.begin(), projected_radii.end(), [](double radius) {
        return std::abs(radius - 12.0) < 1.0e-6;
    }));
    assert(std::any_of(projected_radii.begin(), projected_radii.end(), [](double radius) {
        return std::abs(radius - 4.0) < 1.0e-6;
    }));
    for (const std::string& view : {"front", "side"}) {
        const fs::path output = derive(ring_step, "projection", view, 0.0, "projection-" + view);
        const std::string report = loop_report(output);
        assert(role_count(report, "outer") == 1);
        assert(role_count(report, "hole") == 0);
    }

    const TopoDS_Shape base = BRepPrimAPI_MakeCylinder(axis, 12.0, 8.0).Shape();
    const TopoDS_Shape boss = BRepPrimAPI_MakeCylinder(axis, 5.0, 3.0).Shape();
    gp_Trsf raise_boss;
    raise_boss.SetTranslation(gp_Vec(0, 0, 8.0));
    const TopoDS_Shape raised_boss = BRepBuilderAPI_Transform(boss, raise_boss, Standard_True).Shape();
    BRepAlgoAPI_Fuse boss_fuse(base, raised_boss);
    boss_fuse.Build();
    assert(boss_fuse.IsDone() && BRepCheck_Analyzer(boss_fuse.Shape()).IsValid());
    const fs::path boss_step = root / "raised-boss.step";
    write_step_file(boss_step, {boss_fuse.Shape()});
    const fs::path boss_projection = derive(boss_step, "projection", "top", 0.0, "projection-boss-top");
    const std::string boss_report = loop_report(boss_projection);
    assert(role_count(boss_report, "outer") == 1);
    assert(role_count(boss_report, "hole") == 0);

    BRep_Builder compound_builder;
    TopoDS_Compound two_rings;
    compound_builder.MakeCompound(two_rings);
    compound_builder.Add(two_rings, ring_cut.Shape());
    gp_Trsf shift_ring;
    shift_ring.SetTranslation(gp_Vec(30, 0, 0));
    compound_builder.Add(two_rings, BRepBuilderAPI_Transform(
        ring_cut.Shape(), shift_ring, Standard_True).Shape());
    const fs::path compound_step = root / "two-rings.step";
    write_step_file(compound_step, {two_rings});
    const fs::path compound_projection = derive(
        compound_step, "projection", "top", 0.0, "projection-two-rings");
    const std::string compound_report = loop_report(compound_projection);
    assert(role_count(compound_report, "outer") == 2);
    assert(role_count(compound_report, "hole") == 2);
    std::size_t compound_face_count = 0;
    const TopoDS_Shape compound_profile = read_step(compound_projection / "profile.step");
    for (TopExp_Explorer faces(compound_profile, TopAbs_FACE); faces.More(); faces.Next()) {
        ++compound_face_count;
    }
    assert(compound_face_count == 2);

    BRep_Builder overlapping_builder;
    TopoDS_Compound overlapping_boxes;
    overlapping_builder.MakeCompound(overlapping_boxes);
    overlapping_builder.Add(overlapping_boxes,
        BRepPrimAPI_MakeBox(gp_Pnt(0, 0, 0), 10, 10, 8).Shape());
    overlapping_builder.Add(overlapping_boxes,
        BRepPrimAPI_MakeBox(gp_Pnt(5, 0, 0), 10, 10, 8).Shape());
    const fs::path overlapping_step = root / "overlapping-boxes.step";
    write_step_file(overlapping_step, {overlapping_boxes});
    const fs::path overlapping_projection = derive(
        overlapping_step, "projection", "top", 0.0, "projection-overlapping-boxes");
    const std::string overlapping_report = loop_report(overlapping_projection);
    assert(role_count(overlapping_report, "outer") == 1);
    assert(role_count(overlapping_report, "hole") == 0);
    const TopoDS_Shape overlapping_profile = read_step(overlapping_projection / "profile.step");
    std::size_t overlapping_face_count = 0;
    for (TopExp_Explorer faces(overlapping_profile, TopAbs_FACE); faces.More(); faces.Next()) {
        ++overlapping_face_count;
    }
    assert(overlapping_face_count == 1);
    const std::array<double, 6> overlapping_bounds = shape_bounds(overlapping_profile);
    assert(std::abs(overlapping_bounds[0]) < 1.0e-6);
    assert(std::abs(overlapping_bounds[3] - 15.0) < 1.0e-6);
    assert(std::abs(overlapping_bounds[1]) < 1.0e-6);
    assert(std::abs(overlapping_bounds[4] - 10.0) < 1.0e-6);

    ExecutionContext context;
    const Command import_profile = command(
        1, "import-profile", {text_arg((compound_projection / "profile.step").string())});
    const SlotValue imported_profile = evaluate_command(
        import_profile, {}, "body", false, context);
    assert(imported_profile.kind == SlotValue::Kind::Shape);
    assert(imported_profile.shape.ShapeType() == TopAbs_COMPOUND);

    const std::map<std::uint64_t, SlotValue> imported_slots{{1, imported_profile}};
    const SlotValue offset_profile = evaluate_command(
        command(2, "offset", {number(1.0), ref(1)}), imported_slots, "body", false, context);
    assert(BRepCheck_Analyzer(offset_profile.shape).IsValid());
    const std::vector<double> expanded_radii = circular_edge_radii(offset_profile.shape);
    const auto outer_offsets = std::count_if(expanded_radii.begin(), expanded_radii.end(), [](double radius) {
        return std::abs(radius - 13.0) < 1.0e-6;
    });
    if (outer_offsets != 2) {
        std::fprintf(stderr, "expected two expanded outer radii at 13 mm; found:");
        for (double radius : expanded_radii) std::fprintf(stderr, " %.6f", radius);
        std::fprintf(stderr, "\n");
        std::abort();
    }
    assert(std::count_if(expanded_radii.begin(), expanded_radii.end(), [](double radius) {
        return std::abs(radius - 3.0) < 1.0e-6;
    }) == 2);

    const std::map<std::uint64_t, SlotValue> offset_slots{{2, offset_profile}};
    const SlotValue extruded = evaluate_command(
        command(3, "extrude", {ref(2), number(5.0)}), offset_slots, "body", false, context);
    assert(BRepCheck_Analyzer(extruded.shape).IsValid());
    std::size_t exported_solids = 0;
    for (TopExp_Explorer solids(extruded.shape, TopAbs_SOLID); solids.More(); solids.Next()) {
        ++exported_solids;
    }
    assert(exported_solids == 2);
    const fs::path extruded_step = root / "two-rings-extruded.step";
    write_step_file(extruded_step, {extruded.shape});
    std::size_t roundtrip_solids = 0;
    for (TopExp_Explorer solids(read_step(extruded_step), TopAbs_SOLID); solids.More(); solids.Next()) {
        ++roundtrip_solids;
    }
    assert(roundtrip_solids == 2);
    fs::remove_all(root);
}

void given_overlapping_exact_projection_edges_when_arranged_then_curves_split_and_deduplicate() {
    const TopoDS_Edge first = BRepBuilderAPI_MakeEdge(gp_Pnt(0, 0, 0), gp_Pnt(10, 0, 0)).Edge();
    const TopoDS_Edge overlap = BRepBuilderAPI_MakeEdge(gp_Pnt(5, 0, 0), gp_Pnt(15, 0, 0)).Edge();
    BOPAlgo_Builder arrangement;
    arrangement.SetNonDestructive(Standard_True);
    arrangement.AddArgument(first);
    arrangement.AddArgument(overlap);
    arrangement.Perform();
    assert(!arrangement.HasErrors());
    TopTools_IndexedMapOfShape arranged;
    TopExp::MapShapes(arrangement.Shape(), TopAbs_EDGE, arranged);
    assert(arranged.Extent() == 3);
    std::vector<double> lengths;
    for (int index = 1; index <= arranged.Extent(); ++index) {
        BRepAdaptor_Curve curve(TopoDS::Edge(arranged(index)));
        lengths.push_back(std::abs(curve.LastParameter() - curve.FirstParameter()));
    }
    std::sort(lengths.begin(), lengths.end());
    assert(lengths.size() == 3);
    assert(std::abs(lengths[0] - 5.0) < 1.0e-7);
    assert(std::abs(lengths[1] - 5.0) < 1.0e-7);
    assert(std::abs(lengths[2] - 5.0) < 1.0e-7);
}

void given_exact_conic_arc_when_encoded_for_display_then_preserves_center_radii_and_sweep() {
    const gp_Circ circle(gp_Ax2(gp_Pnt(3, 4, 0), gp_Dir(0, 0, 1)), 7.0);
    const TopoDS_Edge circular_arc = BRepBuilderAPI_MakeEdge(circle, 0.25, 4.5).Edge();
    const std::string circular = exact_display_curve_json(circular_arc).value();
    assert(circular.find("\"kind\":\"circularArc\"") != std::string::npos);
    assert(circular.find("\"centerMm\":[3,4]") != std::string::npos);
    assert(circular.find("\"radiusMm\":7") != std::string::npos);
    assert(circular.find("\"startAngleRad\":0.25") != std::string::npos);
    assert(circular.find("\"sweepAngleRad\":4.25") != std::string::npos);

    const gp_Elips ellipse(gp_Ax2(gp_Pnt(-2, 5, 0), gp_Dir(0, 0, 1)), 9.0, 4.0);
    const TopoDS_Edge elliptical_arc = BRepBuilderAPI_MakeEdge(ellipse, -0.5, 1.25).Edge();
    const std::string elliptical = exact_display_curve_json(elliptical_arc).value();
    assert(elliptical.find("\"kind\":\"ellipticalArc\"") != std::string::npos);
    assert(elliptical.find("\"centerMm\":[-2,5]") != std::string::npos);
    assert(elliptical.find("\"majorRadiusMm\":9") != std::string::npos);
    assert(elliptical.find("\"minorRadiusMm\":4") != std::string::npos);
    assert(elliptical.find("\"startAngleRad\":5.7831853071795862") != std::string::npos);
    assert(elliptical.find("\"sweepAngleRad\":1.75") != std::string::npos);
}

}  // namespace

void given_counterbore_on_back_when_projected_then_hidden_curves_keep_their_visibility() {
    const fs::path root = fs::temp_directory_path() /
        ("ecky-blueprint-visibility-" + std::to_string(
            std::chrono::steady_clock::now().time_since_epoch().count()));
    fs::create_directories(root);
    const TopoDS_Shape block = BRepPrimAPI_MakeBox(30, 30, 10).Shape();
    const TopoDS_Shape bore = BRepPrimAPI_MakeCylinder(
        gp_Ax2(gp_Pnt(15, 15, -1), gp_Dir(0, 0, 1)), 3, 12).Shape();
    const TopoDS_Shape counterbore = BRepPrimAPI_MakeCylinder(
        gp_Ax2(gp_Pnt(15, 15, -1), gp_Dir(0, 0, 1)), 6, 6).Shape();
    const TopoDS_Shape drilled = BRepAlgoAPI_Cut(BRepAlgoAPI_Cut(block, bore).Shape(), counterbore).Shape();
    const fs::path source = root / "counterbore.step";
    write_step_file(source, {drilled});

    const auto has_radius = [](yyjson_val* curves, double radius) {
        std::size_t index, maximum;
        yyjson_val* curve;
        yyjson_arr_foreach(curves, index, maximum, curve) {
            const char* kind = yyjson_get_str(yyjson_obj_get(curve, "kind"));
            if (kind && std::string(kind) == "circle" &&
                std::abs(yyjson_get_num(yyjson_obj_get(curve, "radiusMm")) - radius) < 1e-6) return true;
        }
        return false;
    };
    for (const std::string visibility : {"allEdges", "visibleEdges"}) {
        const fs::path output = root / visibility;
        project_exact_drawing(ProfileDrawingRequest{source, "top", visibility, 0.05}, output);
        yyjson_doc* report = yyjson_read_file((output / "display-edges.json").string().c_str(), 0, nullptr, nullptr);
        assert(report);
        yyjson_val* drawing = yyjson_doc_get_root(report);
        yyjson_val* visible = yyjson_obj_get(drawing, "displayCurves");
        yyjson_val* hidden = yyjson_obj_get(drawing, "hiddenDisplayCurves");
        assert(yyjson_is_arr(hidden));
        assert(has_radius(visible, 3));
        assert(!has_radius(visible, 6));
        assert(has_radius(hidden, 6) == (visibility == "allEdges"));
        yyjson_doc_free(report);
    }
    fs::remove_all(root);
}

void given_independent_booleans_across_parts_and_disjoint_branches_when_scheduled_then_they_overlap_with_parity() {
    auto make_branch_part = [](std::string id, double offset_x) {
        Part part;
        part.part_id = std::move(id);
        part.label = part.part_id;
        part.root = 9;
        part.commands = {
            command(1, "box", {number(12), number(12), number(12)}),
            command(2, "cylinder", {number(3), number(20)}),
            command(3, "translate", {number(6), number(6), number(-2), ref(2)}),
            command(4, "difference", {ref(1), ref(3)}),
            command(5, "box", {number(12), number(12), number(12)}),
            command(6, "cylinder", {number(3), number(20)}),
            command(7, "translate", {number(6), number(6), number(-2), ref(6)}),
            command(8, "difference", {ref(5), ref(7)}),
            command(9, "union", {ref(4), ref(8)}),
        };
        part.commands.push_back(
            command(10, "translate", {number(offset_x), number(0), number(0), ref(9)}));
        part.root = 10;
        return part;
    };
    Plan plan;
    plan.schema_version = 1;
    plan.plan_id = "parallel-booleans-test";
    plan.parts = {
        make_branch_part("a", 0),
        make_branch_part("b", 25),
        make_branch_part("c", 50),
    };

    ExecutionContext serial;
    serial.worker_budget = 1;
    const auto serial_parts = evaluate_plan(plan, std::nullopt, nullptr, serial);

    ExecutionContext parallel;
    parallel.worker_budget = 4;
    const auto parallel_parts = evaluate_plan(plan, std::nullopt, nullptr, parallel);
    assert(parallel.peak_dag_concurrency >= 2);
    assert(parallel.peak_total_allocated_cpu_units <= parallel.worker_budget);
    assert(bounds(serial_parts) == bounds(parallel_parts));
    assert(std::abs(signed_volume(serial_parts) - signed_volume(parallel_parts)) < 1.0e-6);
}

void given_stat_errors_when_evicting_then_valid_cache_entries_survive() {
    const fs::path root = fs::temp_directory_path() / ("ecky-eviction-test-" + ecky::cache_staging_suffix());
    const fs::path parts = root / "parts";
    fs::create_directories(parts / "invalid-artifact.brepbin");
    fs::create_directory(parts / "invalid-metadata.meta");
    std::ofstream(parts / "invalid-metadata.brepbin") << "artifact";
    std::ofstream(parts / "valid.brepbin") << "artifact";
    std::ofstream(parts / "valid.meta") << "metadata";
    const auto previous = g_cache_budget_override.exchange(1024);
    evict_cache_to_budget(root);
    g_cache_budget_override.store(previous);
    assert(fs::is_regular_file(parts / "valid.brepbin"));
    assert(fs::is_regular_file(parts / "valid.meta"));
    fs::remove_all(root);
}

void given_an_unsafe_stl_filename_when_exporting_then_it_is_rejected() {
    ShapeRecord part;
    for (const std::string& name : std::vector<std::string>{
             "", ".", "..", "../escape", "a\\b", "a:b", std::string("a\0b", 3)}) {
        part.part_id = name;
        part.label = name;
        bool rejected = false;
        try {
            (void)part_stl_name(part);
        } catch (const EvalError&) {
            rejected = true;
        }
        assert(rejected);
    }
    part.part_id.clear();
    part.label = "part name";
    assert(part_stl_name(part) == "part name");
}

void given_nonfinite_or_out_of_range_vertices_when_welding_then_they_are_rejected() {
    StlVertexWelder welder;
    for (double coordinate : {std::numeric_limits<double>::quiet_NaN(),
                              std::numeric_limits<double>::infinity(), 1e20, -1e20}) {
        bool rejected = false;
        try {
            (void)welder.weld(gp_Pnt(coordinate, 0, 0));
        } catch (const EvalError&) {
            rejected = true;
        }
        assert(rejected);
    }
}

void given_no_open_map_when_writing_map_entries_then_messagepack_rejects_them() {
    ecky::TopologyMessagePack out;
    const auto rejects = [](auto action) {
        try {
            action();
            return false;
        } catch (const std::logic_error&) {
            return true;
        }
    };
    assert(rejects([&] { out.end(); }));
    assert(rejects([&] { out.key("key"); }));
    out.array();
    assert(rejects([&] { out.key("key"); }));
    assert(rejects([&] { out.append_raw_map_entries("", 0); }));
    out.end();
}

int main() {
    given_stat_errors_when_evicting_then_valid_cache_entries_survive();
    given_an_unsafe_stl_filename_when_exporting_then_it_is_rejected();
    given_nonfinite_or_out_of_range_vertices_when_welding_then_they_are_rejected();
    given_no_open_map_when_writing_map_entries_then_messagepack_rejects_them();
    given_counterbore_on_back_when_projected_then_hidden_curves_keep_their_visibility();
    given_linear_sweep_when_path_has_authored_corners_then_all_corners_shape_sweep();
    given_multi_point_linear_sweep_when_path_has_corners_then_volume_tracks_full_path();
    given_curved_sampled_sweep_when_profile_is_round_then_section_keeps_nine_by_nine_span();
    given_oversized_linear_sweep_when_sections_exceed_bound_then_it_fails_before_loft();
    given_independent_ready_nodes_when_scheduled_then_order_release_budget_and_parity_hold();
    given_independent_booleans_across_parts_and_disjoint_branches_when_scheduled_then_they_overlap_with_parity();
    given_resolved_runner_plan_when_identity_is_built_then_only_semantics_and_native_runtime_enter();
    given_bad_ready_node_when_evaluated_then_failure_stops_publication();
    given_boolean_work_when_leased_then_outer_plus_nested_never_exceeds_budget();
    given_boolean_commands_when_plan_is_evaluated_then_context_records_compact_timings();
    given_four_shared_boolean_operands_when_fused_privately_then_inputs_and_result_topology_hold();
    given_four_operands_when_one_pave_filler_materializes_full_and_subset_fuses_then_parity_holds();
    given_level_b_cache_when_root_changes_then_hit_prunes_dependencies_and_corruption_recomputes();
    given_localized_edit_when_other_part_cache_is_clean_then_zero_clean_commands_and_topology_hold();
    given_render_failure_when_cache_staged_then_transaction_publishes_zero_entries();
    given_partial_union_cache_when_one_half_changes_then_other_half_hits_without_four_way_fill();
    given_hybrid_lid_when_cached_and_exported_then_mesh_closure_reuses_and_step_is_faceted();
    given_mesh_domain_part_when_brep_operands_reach_boolean_then_closure_stays_mesh();
    given_outer_only_policy_when_grouped_union_executes_then_authored_nary_path_stays_baseline();
    given_partial_union_side_outputs_when_render_fails_then_none_publish_and_corruption_recomputes();
    given_boolean_cutter_when_face_is_generated_then_authored_support_surface_survives();
    given_fused_capsule_cutter_when_cut_repeats_then_authored_faces_survive();
    given_annular_profile_when_offset_positive_or_negative_then_both_boundaries_move_and_hole_survives();
    given_overlapping_exact_projection_edges_when_arranged_then_curves_split_and_deduplicate();
    given_exact_conic_arc_when_encoded_for_display_then_preserves_center_radii_and_sweep();
    given_exact_drawing_projection_when_step_has_surfaced_loose_face_then_retains_all_geometry();
    given_native_profile_derivation_when_sectioned_or_projected_then_exact_loops_respect_material_occupancy();
}
