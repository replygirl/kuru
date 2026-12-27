//! Local file selection uses the same authorization target and retained
//! directory as a native read. Only prepared pixels leave this boundary.
use super::*;
use crate::images::{MAX_SOURCE_BYTES, PreparedImage};

const UNREADABLE: &str = "choose a readable image file under the project root";

impl ToolHost {
    /// Capture the bytes now. Submitting the resulting image never reopens
    /// the pathname and a later retry cannot replace its contents.
    pub async fn capture_image(
        &self,
        path: &str,
        approval: Option<&ApprovalSender>,
        hold: Option<crate::InvocationHold>,
    ) -> Result<PreparedImage> {
        ensure!(
            !path.is_empty() && !path.chars().any(char::is_control),
            UNREADABLE
        );
        let args = json!({"path": path});
        let (_, target) = self
            .permission_facts("file_read", &args)
            .await
            .map_err(|_| anyhow::anyhow!(UNREADABLE))?;
        let target = target.context(UNREADABLE)?;
        let access = self
            .authorize_search_candidate(NativeTool::FileRead, &target, &args, approval)
            .await
            .map_err(|_| anyhow::anyhow!(UNREADABLE))?;
        let refusal = match access {
            SearchCandidateAccess::Allowed => {
                let path = path.to_owned();
                return self
                    .files
                    .run_blocking(move |files| {
                        let _hold = hold;
                        files.image(&path, &target)
                    })
                    .await;
            }
            SearchCandidateAccess::Denied => ToolFailureKind::PermissionDenied,
            SearchCandidateAccess::PermissionRequired => ToolFailureKind::PermissionRequired,
        };
        Err(ProjectedToolError::new(refusal, "file_read for image attachment".into()).into())
    }
}

impl FileTools {
    pub(super) fn image(
        &self,
        path: &str,
        target: &ProjectRelativeTarget,
    ) -> Result<PreparedImage> {
        let actual = self
            .validated_permission_target(path, false)
            .map_err(|_| anyhow::anyhow!(UNREADABLE))?;
        ensure!(&actual == target, "image permission target changed");
        // Keep OS diagnostics private. Only bounded, source-independent
        // preparation errors are suitable for display.
        self.with_read_file(path, |file, extent| Ok(read_image(file, extent)))
            .map_err(|_| anyhow::anyhow!(UNREADABLE))?
    }
}

fn read_image(mut file: std::fs::File, extent: u64) -> Result<PreparedImage> {
    ensure!(
        extent <= MAX_SOURCE_BYTES as u64,
        "image file exceeds 20 MiB"
    );
    let mut bytes = vec![0; extent as usize];
    file.read_exact(&mut bytes)
        .map_err(|_| anyhow::anyhow!(UNREADABLE))?;
    ensure!(
        file.metadata().is_ok_and(|m| m.len() == extent),
        "image file changed"
    );
    PreparedImage::from_source(&bytes)
}

#[cfg(test)]
mod tests;
