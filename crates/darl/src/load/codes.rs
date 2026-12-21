//! The reference page of diagnostic codes, `docs/codes.md`: one section
//! per code, for `darl explain` and for the rules of a SARIF log.

use darl_core::diagnostic::Code;

// ========================================================================
// Constants
// ========================================================================

/// One section per code, headed `## DRL2004 unknown-key`.
pub const CODES_PAGE: &str = include_str!("../../docs/codes.md");
const SECTION_START: &str = "## ";

// ========================================================================
// Sections
// ========================================================================

/// The section of `docs/codes.md` for `code`, heading included.
pub fn code_section(code: Code) -> Option<&'static str> {
    let heading = format!("{SECTION_START}{code} {}", code.name());
    let start = CODES_PAGE.find(&format!("{heading}\n"))?;
    let rest = &CODES_PAGE[start..];
    let end = rest[heading.len()..]
        .find(&format!("\n{SECTION_START}"))
        .map_or(rest.len(), |end| heading.len() + end);
    Some(rest[..end].trim_end())
}

/// What `code` means: its section of `docs/codes.md` without the heading.
pub fn code_meaning(code: Code) -> Option<&'static str> {
    let (_, body) = code_section(code)?.split_once('\n')?;
    Some(body.trim())
}
