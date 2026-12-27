#![feature(rustc_private, default_field_values)]

extern crate rustc_ast;
extern crate rustc_errors;
extern crate rustc_span;

use rustc_ast::ast::ExprKind;
use rustc_errors::DiagDecorator;
use rustc_lint::{EarlyContext, EarlyLintPass, LintContext};
use rustc_span::{FileName, Span};

#[derive(Default)]
struct BanDebugMacros;

dylint_linting::impl_pre_expansion_lint! {
    /// ### What it does
    ///
    /// Bans the debug markers `dbg!`, `todo!` and `unimplemented!` inside
    /// production sources: every `crates/<crate>/src/**` file of the Timbre
    /// workspace, inline unit-test modules included.
    ///
    /// ### Why
    ///
    /// The repository convention is `anyhow` + a readable message on IO and
    /// parse paths (the NFR), and diagnostics go through `tracing`. A
    /// `dbg!`, `todo!` or `unimplemented!` left in a build is user-visible
    /// noise that CI-side greps miss and that pre-expansion AST walking
    /// catches even inside `#[cfg]`-elided code. Test-only crates under
    /// `crates/*/tests/` stay out of scope.
    ///
    /// Adapted from obs-rust's `dylints/ban_platform_cfg_outside_boundary`.
    pub BAN_DEBUG_MACROS,
    Deny,
    "debug macros (dbg!, todo!, unimplemented!) do not belong in production sources",
    BanDebugMacros::default()
}

/// The banned macro names, by their final path segment.
const MARKERS: [&str; 3] = ["dbg", "todo", "unimplemented"];

impl EarlyLintPass for BanDebugMacros {
    fn check_expr(&mut self, cx: &EarlyContext<'_>, expr: &rustc_ast::ast::Expr) {
        if let ExprKind::MacCall(mac) = &expr.kind {
            let Some(segment) = mac.path.segments.last() else {
                return;
            };
            let name = segment.ident.name.as_str();
            if !MARKERS.contains(&name.as_ref()) {
                return;
            }
            let file = source_filename(cx, expr.span);
            if !in_scope(&file) {
                return;
            }
            emit(cx, expr.span, name);
        }
    }
}

fn emit(cx: &EarlyContext<'_>, span: Span, name: &str) {
    cx.opt_span_lint(
        BAN_DEBUG_MACROS,
        Some(span),
        DiagDecorator(move |diag| {
            diag.primary_message(format!(
                "delete the `{name}!` call before merging; production sources \
                 must not contain debug markers, use `tracing` instead"
            ));
        }),
    );
}

/// Production sources this lint applies to: every `crates/<crate>/src/**`
/// file of the repository, inline unit-test modules included, plus this
/// lint's own `ui/` fixtures. Path-included tests that physically live
/// under `tests/` stay out of scope.
fn in_scope(filename: &str) -> bool {
    // Resolve `..` first: a `#[path]`-included test reaches here as
    // `crates/<crate>/src/../tests/...`, which is physically under tests/.
    let normalized = resolve_dot_dot(&filename.to_lowercase().replace('\\', "/"));
    if normalized.starts_with("ui/") || normalized.contains("/ui/") {
        return true;
    }
    let Some(marker) = normalized.rfind("crates/") else {
        return false;
    };
    let relative = &normalized[marker + "crates/".len()..];
    let Some((_crate, rest)) = relative.split_once('/') else {
        return false;
    };
    rest.starts_with("src/") && rest.ends_with(".rs") && !rest.contains("src/../tests/")
}

fn resolve_dot_dot(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            ".." if parts.last().is_some_and(|last| !last.is_empty() && *last != "..") => {
                parts.pop();
            }
            "." => {}
            _ => parts.push(part),
        }
    }
    parts.join("/")
}

fn source_filename(cx: &EarlyContext<'_>, span: Span) -> String {
    match cx.sess().source_map().span_to_filename(span) {
        FileName::Real(real_filename) => real_filename
            .local_path()
            .map(|path| path.to_string_lossy().into_owned())
            .unwrap_or_else(|| {
                real_filename
                    .path(rustc_span::RemapPathScopeComponents::DIAGNOSTICS)
                    .to_string_lossy()
                    .into_owned()
            }),
        filename => filename
            .display(rustc_span::RemapPathScopeComponents::DIAGNOSTICS)
            .to_string(),
    }
}

#[cfg(test)]
mod check {
    use super::*;

    #[test]
    fn ui() {
        dylint_testing::ui_test(env!("CARGO_PKG_NAME"), "ui");
    }

    #[test]
    fn scope_covers_production_sources_and_fixtures() {
        for path in [
            "/repo/crates/myvideo-app/src/ui.rs",
            "/repo/crates/player-core/src/sub/../app.rs",
            "/repo/crates/media-tools/src/burn.rs",
            "/repo/crates/myvideo-app/src/gen.rs",
            "/repo/dylints/soldr_dylints/ui/disallowed_debug_markers.rs",
        ] {
            assert!(in_scope(path), "{path}");
        }
        for path in [
            "/repo/crates/player-core/tests/ring.rs",
            // A `#[path]`-included test file: physically under tests/.
            "/repo/crates/player-core/src/../tests/threading.rs",
            "/repo/branding/timbre-icon.rs",
            "/repo/target/debug/build/out.rs",
        ] {
            assert!(!in_scope(path), "{path}");
        }
    }
}