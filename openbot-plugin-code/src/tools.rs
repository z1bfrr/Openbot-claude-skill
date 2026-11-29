use openbot_plugin_api::{PluginError, PluginResult};
use rmcp::model::{Tool, CallToolRequestParam, CallToolResult, Content};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::PathBuf;
use tokio::process::Command;
use walkdir::WalkDir;

/// Tool: cargo_check - Run `cargo check` on workspace or package
#[derive(Debug, Deserialize, Serialize)]
pub struct CargoCheckArgs {
    pub package: Option<String>,
    pub workspace: Option<bool>,
    pub all_targets: Option<bool>,
}

pub async fn cargo_check(args: CargoCheckArgs, workspace_path: &PathBuf) -> PluginResult<CallToolResult> {
    let mut cmd = Command::new("cargo");
    cmd.arg("check");
    cmd.current_dir(workspace_path);

    if args.workspace.unwrap_or(true) {
        cmd.arg("--workspace");
    }
    if let Some(pkg) = args.package {
        cmd.arg("--package").arg(&pkg);
    }
    if args.all_targets.unwrap_or(false) {
        cmd.arg("--all-targets");
    }

    let output = cmd.output().await
        .map_err(|e| PluginError::ExecutionFailed(format!("Failed to run cargo check: {}", e)))?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    if output.status.success() {
        Ok(CallToolResult {
            content: vec![Content::text(format!("✅ cargo check passed\n{}", stdout))],
            is_error: Some(false),
        })
    } else {
        Ok(CallToolResult {
            content: vec![Content::text(format!("❌ cargo check failed\n{}\n{}", stdout, stderr))],
            is_error: Some(true),
        })
    }
}

/// Tool: cargo_test - Run `cargo test`
#[derive(Debug, Deserialize, Serialize)]
pub struct CargoTestArgs {
    pub package: Option<String>,
    pub test: Option<String>,
    pub workspace: Option<bool>,
    pub no_run: Option<bool>,
    pub lib: Option<bool>,
    pub bins: Option<bool>,
    pub examples: Option<bool>,
}

pub async fn cargo_test(args: CargoTestArgs, workspace_path: &PathBuf) -> PluginResult<CallToolResult> {
    let mut cmd = Command::new("cargo");
    cmd.arg("test");
    cmd.current_dir(workspace_path);

    if args.workspace.unwrap_or(true) {
        cmd.arg("--workspace");
    }
    if let Some(pkg) = args.package {
        cmd.arg("--package").arg(&pkg);
    }
    if let Some(test) = args.test {
        cmd.arg("--test").arg(&test);
    }
    if args.no_run.unwrap_or(false) {
        cmd.arg("--no-run");
    }
    if args.lib.unwrap_or(false) {
        cmd.arg("--lib");
    }
    if args.bins.unwrap_or(false) {
        cmd.arg("--bins");
    }
    if args.examples.unwrap_or(false) {
        cmd.arg("--examples");
    }

    let output = cmd.output().await
        .map_err(|e| PluginError::ExecutionFailed(format!("Failed to run cargo test: {}", e)))?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    if output.status.success() {
        Ok(CallToolResult {
            content: vec![Content::text(format!("✅ cargo test passed\n{}", stdout))],
            is_error: Some(false),
        })
    } else {
        Ok(CallToolResult {
            content: vec![Content::text(format!("❌ cargo test failed\n{}\n{}", stdout, stderr))],
            is_error: Some(true),
        })
    }
}

/// Tool: cargo_fmt - Run `cargo fmt --check`
#[derive(Debug, Deserialize, Serialize)]
pub struct CargoFmtArgs {
    pub check: Option<bool>,
    pub package: Option<String>,
}

pub async fn cargo_fmt(args: CargoFmtArgs, workspace_path: &PathBuf) -> PluginResult<CallToolResult> {
    let mut cmd = Command::new("cargo");
    cmd.arg("fmt");
    cmd.current_dir(workspace_path);

    if args.check.unwrap_or(true) {
        cmd.arg("--check");
    }
    if let Some(pkg) = args.package {
        cmd.arg("--package").arg(&pkg);
    }

    let output = cmd.output().await
        .map_err(|e| PluginError::ExecutionFailed(format!("Failed to run cargo fmt: {}", e)))?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    if output.status.success() {
        Ok(CallToolResult {
            content: vec![Content::text(format!("✅ cargo fmt passed\n{}", stdout))],
            is_error: Some(false),
        })
    } else {
        Ok(CallToolResult {
            content: vec![Content::text(format!("❌ cargo fmt failed\n{}\n{}", stdout, stderr))],
            is_error: Some(true),
        })
    }
}

/// Tool: cargo_clippy - Run `cargo clippy`
#[derive(Debug, Deserialize, Serialize)]
pub struct CargoClippyArgs {
    pub package: Option<String>,
    pub workspace: Option<bool>,
    pub deny_warnings: Option<bool>,
}

pub async fn cargo_clippy(args: CargoClippyArgs, workspace_path: &PathBuf) -> PluginResult<CallToolResult> {
    let mut cmd = Command::new("cargo");
    cmd.arg("clippy");
    cmd.current_dir(workspace_path);

    if args.workspace.unwrap_or(true) {
        cmd.arg("--workspace");
    }
    if let Some(pkg) = args.package {
        cmd.arg("--package").arg(&pkg);
    }
    if args.deny_warnings.unwrap_or(true) {
        cmd.arg("-D").arg("warnings");
    }

    let output = cmd.output().await
        .map_err(|e| PluginError::ExecutionFailed(format!("Failed to run cargo clippy: {}", e)))?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    if output.status.success() {
        Ok(CallToolResult {
            content: vec![Content::text(format!("✅ cargo clippy passed\n{}", stdout))],
            is_error: Some(false),
        })
    } else {
        Ok(CallToolResult {
            content: vec![Content::text(format!("❌ cargo clippy failed\n{}\n{}", stdout, stderr))],
            is_error: Some(true),
        })
    }
}

/// Tool: lint_all - Run fmt + clippy + check
#[derive(Debug, Deserialize, Serialize)]
pub struct LintAllArgs {
    pub package: Option<String>,
}

pub async fn lint_all(args: LintAllArgs, workspace_path: &PathBuf) -> PluginResult<CallToolResult> {
    let mut results = Vec::new();
    let mut all_passed = true;

    // fmt
    let fmt_result = cargo_fmt(CargoFmtArgs { check: Some(true), package: args.package.clone() }, workspace_path).await?;
    all_passed &= !fmt_result.is_error.unwrap_or(false);
    results.push(format!("fmt: {}", if fmt_result.is_error.unwrap_or(false) { "FAIL" } else { "PASS" }));

    // clippy
    let clippy_result = cargo_clippy(CargoClippyArgs { package: args.package.clone(), workspace: Some(true), deny_warnings: Some(true) }, workspace_path).await?;
    all_passed &= !clippy_result.is_error.unwrap_or(false);
    results.push(format!("clippy: {}", if clippy_result.is_error.unwrap_or(false) { "FAIL" } else { "PASS" }));

    // check
    let check_result = cargo_check(CargoCheckArgs { package: args.package, workspace: Some(true), all_targets: Some(true) }, workspace_path).await?;
    all_passed &= !check_result.is_error.unwrap_or(false);
    results.push(format!("check: {}", if check_result.is_error.unwrap_or(false) { "FAIL" } else { "PASS" }));

    let summary = format!("🔍 Lint Summary:\n{}", results.join("\n"));

    Ok(CallToolResult {
        content: vec![Content::text(summary)],
        is_error: Some(!all_passed),
    })
}

/// Tool: git_status - Get git status
#[derive(Debug, Deserialize, Serialize)]
pub struct GitStatusArgs {
    pub path: Option<String>,
}

pub async fn git_status(args: GitStatusArgs, workspace_path: &PathBuf) -> PluginResult<CallToolResult> {
    let path = args.path.map(PathBuf::from).unwrap_or_else(|| workspace_path.clone());

    let repo = git2::Repository::open(&path)
        .map_err(|e| PluginError::ExecutionFailed(format!("Failed to open git repo: {}", e)))?;

    let statuses = repo.statuses(None)
        .map_err(|e| PluginError::ExecutionFailed(format!("Failed to get git status: {}", e)))?;

    let mut output = String::new();
    output.push_str(&format!("📁 Repository: {}\n", path.display()));
    output.push_str(&format!("📊 Files changed: {}\n\n", statuses.len()));

    for entry in statuses.iter() {
        let status = entry.status();
        let path = entry.path().unwrap_or("<unknown>");
        let status_str = if status.is_index_new() { "A" }
            else if status.is_index_modified() { "M" }
            else if status.is_index_deleted() { "D" }
            else if status.is_index_renamed() { "R" }
            else if status.is_wt_new() { "?" }
            else if status.is_wt_modified() { "M" }
            else if status.is_wt_deleted() { "D" }
            else if status.is_wt_renamed() { "R" }
            else { " " };
        output.push_str(&format!("  {} {}\n", status_str, path));
    }

    Ok(CallToolResult {
        content: vec![Content::text(output)],
        is_error: Some(false),
    })
}

/// Tool: git_diff - Show git diff
#[derive(Debug, Deserialize, Serialize)]
pub struct GitDiffArgs {
    pub file: Option<String>,
    pub staged: Option<bool>,
}

pub async fn git_diff(args: GitDiffArgs, workspace_path: &PathBuf) -> PluginResult<CallToolResult> {
    let repo = git2::Repository::open(workspace_path)
        .map_err(|e| PluginError::ExecutionFailed(format!("Failed to open git repo: {}", e)))?;

    let mut diff_opts = git2::DiffOptions::new();
    if args.staged.unwrap_or(false) {
        diff_opts.include_typechange(true);
    }

    let diff = if let Some(file) = args.file {
        let head = repo.head()?.peel_to_tree()?;
        let index = repo.index()?;
        let worktree = repo.workdir().unwrap();
        let file_path = worktree.join(file);

        if args.staged.unwrap_or(false) {
            repo.diff_tree_to_index(Some(&head), Some(&index), Some(&mut diff_opts))?
        } else {
            repo.diff_index_to_workdir(Some(&index), Some(&mut diff_opts))?
        }
    } else {
        let head = repo.head()?.peel_to_tree()?;
        let index = repo.index()?;
        if args.staged.unwrap_or(false) {
            repo.diff_tree_to_index(Some(&head), Some(&index), Some(&mut diff_opts))?
        } else {
            repo.diff_index_to_workdir(Some(&index), Some(&mut diff_opts))?
        }
    };

    let mut output = String::new();
    diff.print(git2::DiffFormat::Patch, |_delta, _hunk, line| {
        output.push_str(&format!("{}\n", String::from_utf8_lossy(line.content())));
        true
    })?;

    Ok(CallToolResult {
        content: vec![Content::text(if output.is_empty() { "No changes".to_string() } else { output })],
        is_error: Some(false),
    })
}

/// Tool: git_commit - Create a commit
#[derive(Debug, Deserialize, Serialize)]
pub struct GitCommitArgs {
    pub message: String,
    pub add_all: Option<bool>,
    pub signoff: Option<bool>,
}

pub async fn git_commit(args: GitCommitArgs, workspace_path: &PathBuf) -> PluginResult<CallToolResult> {
    let repo = git2::Repository::open(workspace_path)
        .map_err(|e| PluginError::ExecutionFailed(format!("Failed to open git repo: {}", e)))?;

    let mut index = repo.index()
        .map_err(|e| PluginError::ExecutionFailed(format!("Failed to get index: {}", e)))?;

    if args.add_all.unwrap_or(true) {
        index.add_all(["*"].iter(), git2::IndexAddOption::DEFAULT, None)
            .map_err(|e| PluginError::ExecutionFailed(format!("Failed to add all: {}", e)))?;
    }

    index.write()
        .map_err(|e| PluginError::ExecutionFailed(format!("Failed to write index: {}", e)))?;

    let tree_id = index.write_tree()
        .map_err(|e| PluginError::ExecutionFailed(format!("Failed to write tree: {}", e)))?;
    let tree = repo.find_tree(tree_id)
        .map_err(|e| PluginError::ExecutionFailed(format!("Failed to find tree: {}", e)))?;

    let parent_commit = repo.head()
        .and_then(|h| h.peel_to_commit())
        .ok();

    let signature = repo.signature()
        .map_err(|e| PluginError::ExecutionFailed(format!("Failed to get signature: {}", e)))?;

    let commit_msg = if args.signoff.unwrap_or(false) {
        format!("{}\n\nSigned-off-by: {} <{}>", args.message, signature.name().unwrap_or(""), signature.email().unwrap_or(""))
    } else {
        args.message
    };

    let commit_id = repo.commit(
        Some("HEAD"),
        &signature,
        &signature,
        &commit_msg,
        &tree,
        parent_commit.as_ref().map(|c| c).as_slice(),
    ).map_err(|e| PluginError::ExecutionFailed(format!("Failed to commit: {}", e)))?;

    Ok(CallToolResult {
        content: vec![Content::text(format!("✅ Committed: {}", commit_id))],
        is_error: Some(false),
    })
}