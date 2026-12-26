use std::fmt;

use serde::Serialize;

/// No host identifiers, account names, or credential paths are exposed.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CredentialLocation {
    Native,
    PrivateFile,
}

impl fmt::Display for CredentialLocation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Native => "operating system credential store",
            Self::PrivateFile => "private credential file",
        })
    }
}

/// A local credential refusal. Backend errors can include confidential
/// details, so the caller only receives one of these fixed outcomes.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CredentialIssue {
    Locked,
    Denied,
    Unavailable,
    Changed,
    Missing,
    /// The binding belongs to the directory that this one was copied from.
    Foreign,
    Invalid,
}

impl fmt::Display for CredentialIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Locked => "ChatGPT credential store is locked or needs approval. Unlock it in your desktop session. If it is already unlocked, allow the current Kuru executable in its access settings, then retry.",
            Self::Denied => "ChatGPT credential store denied access. Allow Kuru in the operating system's credential settings and retry.",
            Self::Unavailable => "ChatGPT credential store is unavailable. Restore the original credential service in your user session and retry.",
            Self::Changed => "ChatGPT credential storage changed. Retry when the other sign-in operation has finished.",
            Self::Missing => "ChatGPT native credential is missing. Restore the original credential store, or run kuru login to sign in again.",
            Self::Foreign => "This ChatGPT sign-in belongs to another Kuru data directory. Run kuru login to sign in here.",
            Self::Invalid => "ChatGPT native credential or binding is invalid. Restore the original Kuru data directory and credential store.",
        })
    }
}

impl std::error::Error for CredentialIssue {}

#[cfg(test)]
mod tests {
    use super::*;

    /// macOS returns one status when a prompt would be needed, whether the
    /// keychain is locked or the item does not list this executable.
    #[test]
    fn a_locked_store_also_explains_executable_access() {
        let text = CredentialIssue::Locked.to_string();
        assert!(text.contains("locked") && text.contains("current Kuru executable"));
    }
}
