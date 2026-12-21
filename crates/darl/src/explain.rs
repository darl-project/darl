//! The `explain` command, and the codes the `darl` command reports: each
//! with a section of `docs/codes.md`, found by code or short name.

use std::process::ExitCode;

use color_eyre::eyre::bail;
use darl::diagnostic::Code;
use darl::diagnostic::codes::CODES as SHARED_CODES;
use darl::sema::codes::CODES as SEMA_CODES;
use darl::syntax::codes::CODES as SYNTAX_CODES;
use darl_json::CODES as JSON_CODES;
use darl_kdl::CODES as KDL_CODES;
use darl_toml::CODES as TOML_CODES;
use darl_yaml::CODES as YAML_CODES;

use darl::load::{ENV_CODES, code_section};

use super::{ExplainArgs, Result};

// ========================================================================
// Constants
// ========================================================================

const CODE_PREFIX: &str = "DRL";

// ========================================================================
// Command
// ========================================================================

/// Prints the section of `docs/codes.md` for one code.
pub(crate) fn run(args: &ExplainArgs) -> Result<ExitCode> {
    let code = find_code(&args.code)?;
    let section = code_section(code).expect("every code has a section, as a test checks");
    println!("{section}");
    Ok(ExitCode::SUCCESS)
}

// ========================================================================
// Codes
// ========================================================================

/// Every code the `darl` command may report.
pub(crate) fn all_codes() -> impl Iterator<Item = Code> {
    [
        SYNTAX_CODES,
        SHARED_CODES,
        SEMA_CODES,
        JSON_CODES,
        TOML_CODES,
        YAML_CODES,
        ENV_CODES,
        KDL_CODES,
    ]
    .into_iter()
    .flatten()
    .copied()
}

/// The code `text` names: `DRL2004`, in any case, or `unknown-key`.
pub(crate) fn find_code(text: &str) -> Result<Code> {
    let number = text
        .get(..CODE_PREFIX.len())
        .filter(|prefix| prefix.eq_ignore_ascii_case(CODE_PREFIX))
        .and_then(|_| text[CODE_PREFIX.len()..].parse::<u16>().ok());
    let found = all_codes().find(|code| Some(code.number()) == number || code.name() == text);
    match found {
        Some(code) => Ok(code),
        None => {
            bail!("`{text}` is not a diagnostic code; codes look like `DRL2004` or `unknown-key`")
        }
    }
}

// ========================================================================
// Tests
// ========================================================================

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use darl::load::CODES_PAGE;

    use super::*;

    /// How `docs/codes.md` heads each code's section.
    const SECTION_START: &str = "## ";

    #[test]
    fn test_every_code_has_one_name_and_one_section() {
        let mut numbers = BTreeSet::new();
        let mut names = BTreeSet::new();
        for code in all_codes() {
            assert!(numbers.insert(code.number()), "{code} is listed twice");
            assert!(
                names.insert(code.name()),
                "`{}` names two codes",
                code.name()
            );
            assert!(
                code_section(code).is_some(),
                "{code} {} has no section",
                code.name()
            );
        }
        let documented = CODES_PAGE
            .lines()
            .filter_map(|line| line.strip_prefix(SECTION_START)?.strip_prefix(CODE_PREFIX))
            .filter_map(|rest| rest.get(..4)?.parse::<u16>().ok());
        for number in documented {
            let host_binding = number / 1000 == 7;
            assert!(
                numbers.contains(&number) || host_binding,
                "DRL{number:04} is documented but never reported"
            );
        }
    }

    #[test]
    fn test_find_code_takes_a_code_or_a_name() {
        assert_eq!(find_code("DRL2004").unwrap().name(), "unknown-key");
        assert_eq!(find_code("drl2004").unwrap().name(), "unknown-key");
        assert_eq!(find_code("unknown-key").unwrap().number(), 2004);
        assert!(find_code("DRL9999").is_err());
        assert!(find_code("no-such-code").is_err());
    }

    #[test]
    fn test_section_stops_at_the_next_code() {
        let text = code_section(find_code("DRL2004").unwrap()).unwrap();
        assert!(text.starts_with("## DRL2004 unknown-key\n"), "{text}");
        assert!(!text.contains("DRL2005"), "{text}");
    }
}
