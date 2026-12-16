//! Shared harness for data-driven replay/solver engine tests.
//!
//! Migrated modules keep one typed row table plus a runner function holding the
//! verbatim original assertions, and expand each row into an individually named
//! `#[test]` through [`data_driven_cases!`]. Tables stay in typed Rust on
//! purpose: the runners drive crate-private [`ReplayState`](super::ReplayState)
//! internals, so serialized case data would need an ad hoc state-patch
//! interpreter.

use std::collections::BTreeSet;

/// Generate one `#[test]` per data row plus a table validity test.
///
/// ```ignore
/// crate::data_driven_cases! {
///     table: MY_CASES,
///     run: run_my_case,
///     suite: "replay::tests_example::my_loop_test",
///     valid: my_loop_test_case_table_is_valid,
///     cases: [
///         my_loop_test__row_a => 0,
///         my_loop_test__row_b => 1,
///     ]
/// }
/// ```
///
/// Row indices are checked at runtime by the generated validity test: an
/// out-of-range index, a duplicated index, or a table row no case executes
/// fails that test (fail closed) instead of silently running the wrong row
/// or omitting a row.
#[macro_export]
macro_rules! data_driven_cases {
    (
        table: $table:expr,
        run: $run:path,
        suite: $suite:literal,
        valid: $valid:ident,
        cases: [$($name:ident => $row:expr),* $(,)?]
    ) => {
        $(
            #[test]
            fn $name() {
                $run(&$table[$row]);
            }
        )*
        #[test]
        fn $valid() {
            $crate::replay::tests_data_driven::validate_case_table(
                $suite,
                &[$(stringify!($name)),*],
                &[$(($row) as usize),*],
                $table.len(),
            )
            .expect("data-driven case table validates");
        }
    };
}

/// Fail-closed validator for generated case tables.
///
/// Rejects empty suites, empty case names, duplicate case names, empty
/// tables, out-of-range row indices, duplicate row indices, and incomplete
/// row coverage (every table row `0..table_len` must be executed by exactly
/// one case). The compiler already rejects duplicate `#[test]` function
/// names; this runtime check additionally guards macro misuse (for example
/// an empty `cases` list, which would otherwise compile to a suite that runs
/// nothing, or two cases sharing one row while another row runs never).
pub(crate) fn validate_case_table(
    suite: &str,
    case_names: &[&str],
    row_indices: &[usize],
    table_len: usize,
) -> Result<(), String> {
    if suite.is_empty() {
        return Err("data-driven suite name must not be empty".to_string());
    }
    if case_names.is_empty() {
        return Err(format!(
            "data-driven suite {suite} must list at least one case"
        ));
    }
    if table_len == 0 {
        return Err(format!("data-driven suite {suite} has an empty case table"));
    }
    if row_indices.len() != case_names.len() {
        return Err(format!(
            "data-driven suite {suite} lists {} cases but {} row indices",
            case_names.len(),
            row_indices.len()
        ));
    }
    let mut seen = BTreeSet::new();
    for name in case_names {
        if name.is_empty() {
            return Err(format!("data-driven suite {suite} has an empty case name"));
        }
        if !seen.insert(*name) {
            return Err(format!(
                "data-driven suite {suite} lists duplicate case {name}"
            ));
        }
    }
    let mut seen_rows = BTreeSet::new();
    for (name, index) in case_names.iter().zip(row_indices.iter()) {
        if *index >= table_len {
            return Err(format!(
                "data-driven suite {suite} case {name} maps to row {index} \
                 outside 0..{table_len}"
            ));
        }
        if !seen_rows.insert(*index) {
            return Err(format!(
                "data-driven suite {suite} maps row {index} twice (duplicate index)"
            ));
        }
    }
    let covered: Vec<usize> = seen_rows.into_iter().collect();
    let expected: Vec<usize> = (0..table_len).collect();
    if covered != expected {
        let missing: Vec<usize> = expected
            .into_iter()
            .filter(|row| !covered.contains(row))
            .collect();
        return Err(format!(
            "data-driven suite {suite} omits table rows {missing:?} \
             ({}/{} rows covered)",
            covered.len(),
            table_len
        ));
    }
    Ok(())
}

#[cfg(test)]
mod loader_tests {
    use super::*;

    #[test]
    fn case_table_validator_accepts_a_unique_complete_suite() {
        assert!(validate_case_table("suite", &["case_a", "case_b"], &[0, 1], 2).is_ok());
        assert!(validate_case_table("suite", &["case_b", "case_a"], &[1, 0], 2).is_ok());
        assert!(validate_case_table("suite", &["only"], &[0], 1).is_ok());
    }

    #[test]
    fn case_table_validator_rejects_empty_suites_names_and_tables() {
        assert!(validate_case_table("suite", &[], &[], 2).is_err());
        assert!(validate_case_table("", &["case_a"], &[0], 1).is_err());
        assert!(validate_case_table("suite", &["case_a", ""], &[0, 1], 2).is_err());
        assert!(validate_case_table("suite", &["case_a"], &[0], 0).is_err());
    }

    #[test]
    fn case_table_validator_rejects_duplicate_case_ids() {
        let error = validate_case_table("suite", &["case_a", "case_a"], &[0, 1], 2)
            .expect_err("duplicate case ids must fail");
        assert!(error.contains("duplicate"), "unexpected error: {error}");
    }

    #[test]
    fn case_table_validator_rejects_duplicate_row_indices() {
        let error = validate_case_table("suite", &["first", "second"], &[0, 0], 2)
            .expect_err("duplicate row indices must fail");
        assert!(error.contains("duplicate"), "unexpected error: {error}");
    }

    #[test]
    fn case_table_validator_rejects_omitted_rows() {
        let error =
            validate_case_table("suite", &["only"], &[0], 2).expect_err("omitted rows must fail");
        assert!(error.contains("omit"), "unexpected error: {error}");
        let error = validate_case_table("suite", &["a", "b"], &[0, 2], 3)
            .expect_err("omitted rows must fail");
        assert!(error.contains("[1]"), "unexpected error: {error}");
    }

    #[test]
    fn case_table_validator_rejects_out_of_range_indices() {
        let error = validate_case_table("suite", &["a", "b"], &[0, 2], 2)
            .expect_err("out-of-range indices must fail");
        assert!(error.contains("outside"), "unexpected error: {error}");
        assert!(validate_case_table("suite", &["a"], &[7], 2).is_err());
    }

    #[test]
    fn case_table_validator_rejects_index_count_mismatch() {
        assert!(validate_case_table("suite", &["a", "b"], &[0], 2).is_err());
        assert!(validate_case_table("suite", &["a"], &[0, 1], 2).is_err());
    }

}
