#![deny(unsafe_op_in_unsafe_fn)]

#[derive(Debug, Clone, PartialEq)]
pub struct SolveEvidence {
    pub solution: Vec<f64>,
    pub factor_time_ms: f64,
    pub solve_time_ms: f64,
}

#[cfg(target_os = "macos")]
#[repr(C)]
struct NativeEvidence {
    status: i32,
    factor_ms: f64,
    solve_ms: f64,
}

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn ecky_accelerate_sparse_solve(
        dimension: i32,
        nonzero_count: isize,
        rows: *const i32,
        columns: *const i32,
        values: *const f64,
        rhs_count: i32,
        rhs: *const f64,
        solution: *mut f64,
    ) -> NativeEvidence;
}

pub fn solve_symmetric_upper(
    dimension: usize,
    rows: &[i32],
    columns: &[i32],
    values: &[f64],
    right_hand_sides_column_major: &[f64],
    rhs_count: usize,
) -> Result<SolveEvidence, String> {
    let rhs_len = dimension
        .checked_mul(rhs_count)
        .ok_or("Accelerate sparse RHS dimensions overflow")?;
    if dimension == 0
        || dimension > i32::MAX as usize
        || rhs_count == 0
        || rhs_count > i32::MAX as usize
        || rows.len() != columns.len()
        || rows.len() != values.len()
        || values.is_empty()
        || right_hand_sides_column_major.len() != rhs_len
    {
        return Err("invalid Accelerate sparse dimensions".into());
    }
    if rows.iter().zip(columns).any(|(&row, &column)| {
        row < 0
            || column < 0
            || row as usize >= dimension
            || column as usize >= dimension
            || row > column
    }) {
        return Err("invalid Accelerate sparse upper-triangle index".into());
    }
    #[cfg(not(target_os = "macos"))]
    {
        Err("Accelerate sparse Cholesky requires macOS".into())
    }
    #[cfg(target_os = "macos")]
    {
        let mut solution = vec![0.0; right_hand_sides_column_major.len()];
        // The validated slices have matching lengths and in-range upper-triangle
        // coordinates. The output allocation is disjoint and matches the RHS size.
        let evidence = unsafe {
            ecky_accelerate_sparse_solve(
                dimension as i32,
                values.len() as isize,
                rows.as_ptr(),
                columns.as_ptr(),
                values.as_ptr(),
                rhs_count as i32,
                right_hand_sides_column_major.as_ptr(),
                solution.as_mut_ptr(),
            )
        };
        if evidence.status != 0 {
            return Err(format!(
                "Accelerate sparse Cholesky status {}",
                evidence.status
            ));
        }
        Ok(SolveEvidence {
            solution,
            factor_time_ms: evidence.factor_ms,
            solve_time_ms: evidence.solve_ms,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::solve_symmetric_upper;

    #[test]
    fn rejects_empty_values() {
        assert_eq!(
            solve_symmetric_upper(1, &[], &[], &[], &[1.0], 1).unwrap_err(),
            "invalid Accelerate sparse dimensions"
        );
    }

    #[test]
    fn rejects_overflowing_rhs_dimensions() {
        assert_eq!(
            solve_symmetric_upper(usize::MAX, &[0], &[0], &[1.0], &[], 2).unwrap_err(),
            "Accelerate sparse RHS dimensions overflow"
        );
    }

    #[test]
    fn rejects_coordinates_outside_the_upper_triangle() {
        for (row, column) in [(-1, 0), (0, -1), (2, 0), (0, 2), (1, 0)] {
            assert_eq!(
                solve_symmetric_upper(2, &[row], &[column], &[1.0], &[1.0; 2], 1).unwrap_err(),
                "invalid Accelerate sparse upper-triangle index"
            );
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn solves_valid_upper_triangle_with_multiple_right_hand_sides() {
        for _ in 0..2 {
            let result = solve_symmetric_upper(
                2,
                &[0, 0, 1],
                &[0, 1, 1],
                &[4.0, 1.0, 3.0],
                &[6.0, 7.0, 14.0, 9.0],
                2,
            )
            .expect("valid sparse solve");
            for (actual, expected) in result.solution.iter().zip([1.0, 2.0, 3.0, 2.0]) {
                assert!((actual - expected).abs() < 1e-12);
            }
        }
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn rejects_accelerate_solves_outside_macos() {
        let error = solve_symmetric_upper(1, &[0], &[0], &[1.0], &[1.0], 1)
            .expect_err("Accelerate sparse solver is macOS-only");

        assert_eq!(error, "Accelerate sparse Cholesky requires macOS");
    }
}
