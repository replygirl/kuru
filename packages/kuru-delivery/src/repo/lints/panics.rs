//! Cargo and Clippy identify the calls. Here we check where the compiler's
//! rules apply and which source attributes may narrow them.

use std::collections::BTreeSet;

use anyhow::{Context, Result};
use syn::{
    Attribute, Expr, Lit, Meta, Token,
    punctuated::Punctuated,
    spanned::Spanned,
    visit::{self, Visit},
};
use toml::Value;

use super::super::blocking::test_only;

const LINTS: [&str; 6] = [
    "unwrap_used",
    "expect_used",
    "panic",
    "unreachable",
    "todo",
    "unimplemented",
];

pub(super) fn protected(name: &str) -> bool {
    name == "unfulfilled_lint_expectations"
        || name
            .strip_prefix("clippy::")
            .is_some_and(|name| name == "restriction" || LINTS.contains(&name))
}

pub(super) fn manifest(name: &str, value: &Value, errors: &mut BTreeSet<String>) {
    // kuru-platform has its own unsafe_code policy. A separate lint table is
    // fine if it repeats every deny, including on new packages.
    let owner = if name == "Cargo.toml" {
        value.get("workspace")
    } else {
        Some(value)
    };
    let lints = owner.and_then(|owner| owner.get("lints"));
    let inherited = name != "Cargo.toml"
        && lints
            .and_then(|v| v.get("workspace"))
            .and_then(Value::as_bool)
            == Some(true);
    let mut missing = BTreeSet::from(LINTS);
    for (tool, prefix) in [("clippy", "clippy::"), ("rust", "")] {
        for (lint, level) in lints
            .and_then(|v| v.get(tool))
            .and_then(Value::as_table)
            .into_iter()
            .flatten()
        {
            let lint = lint.replace('-', "_");
            let path = format!("{prefix}{lint}");
            if !protected(&path) {
                continue;
            }
            let level = level.as_str().or_else(|| level.get("level")?.as_str());
            if matches!(level, Some("deny" | "forbid")) {
                missing.remove(lint.as_str());
            } else {
                errors.insert(format!(
                    "{name}: weakening {path} bypasses the shared clippy panic rules"
                ));
            }
        }
    }
    if !inherited && !missing.is_empty() {
        errors.insert(format!(
            "{name}: inherit or deny the shared clippy panic rules: {}",
            missing.into_iter().collect::<Vec<_>>().join(", ")
        ));
    }
}

pub(super) fn check(path: &str, text: &str, errors: &mut BTreeSet<String>) -> Result<()> {
    if !text.contains("clippy") && !text.contains("unfulfilled_lint_expectations") {
        return Ok(());
    }
    let file = syn::parse_file(text)
        .map_err(|e| anyhow::anyhow!("{e}"))
        .with_context(|| format!("parse {path} for clippy panic rules"))?;
    if !test_only(&file.attrs) {
        Review {
            path,
            errors,
            approved: None,
        }
        .visit_file(&file);
    }
    Ok(())
}

struct Review<'a> {
    path: &'a str,
    errors: &'a mut BTreeSet<String>,
    approved: Option<proc_macro2::LineColumn>,
}

fn targets(meta: &Meta) -> bool {
    let Meta::List(list) = meta else { return false };
    let Ok(entries) = list.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated) else {
        return false;
    };
    if list.path.is_ident("cfg_attr") {
        return entries.iter().skip(1).any(targets);
    }
    ["allow", "warn", "expect"]
        .iter()
        .any(|level| list.path.is_ident(level))
        && entries.iter().any(|entry| {
            protected(
                &entry
                    .path()
                    .segments
                    .iter()
                    .map(|part| part.ident.to_string())
                    .collect::<Vec<_>>()
                    .join("::"),
            )
        })
}

/// Only one reviewed binding may rely on an invariant. A block hidden in
/// the initializer would exempt every statement it contains.
#[derive(Default)]
struct HasBlock(bool);

impl Visit<'_> for HasBlock {
    fn visit_block(&mut self, _: &syn::Block) {
        self.0 = true;
    }
}

fn reviewed(local: &syn::Local) -> Option<proc_macro2::LineColumn> {
    let init = local.init.as_ref()?;
    let Expr::MethodCall(call) = init.expr.as_ref() else {
        return None;
    };
    if init.diverge.is_some() || call.method != "expect" {
        return None;
    }
    let mut blocks = HasBlock::default();
    blocks.visit_expr(&init.expr);
    if blocks.0 {
        return None;
    }
    local.attrs.iter().find_map(|attr| {
        if !attr.path().is_ident("expect") { return None; }
        let args = attr.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated).ok()?;
        let mut args = args.into_iter();
        let (Some(Meta::Path(lint)), Some(Meta::NameValue(reason)), None) = (args.next(),args.next(),args.next()) else {
            return None;
        };
        let mut path = lint.segments.iter();
        let named = path.next().is_some_and(|part| part.ident == "clippy")
            && path.next().is_some_and(|part| part.ident == "expect_used")
            && path.next().is_none();
        (named && reason.path.is_ident("reason")
            && matches!(&reason.value, Expr::Lit(v) if matches!(&v.lit, Lit::Str(s) if !s.value().trim().is_empty())))
            .then(|| attr.span().start())
    })
}

impl<'ast> Visit<'ast> for Review<'_> {
    fn visit_item_mod(&mut self, item: &'ast syn::ItemMod) {
        if !test_only(&item.attrs) {
            visit::visit_item_mod(self, item);
        }
    }

    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        if !test_only(&item.attrs) {
            visit::visit_item_fn(self, item);
        }
    }

    fn visit_item_impl(&mut self, item: &'ast syn::ItemImpl) {
        if !test_only(&item.attrs) {
            visit::visit_item_impl(self, item);
        }
    }

    fn visit_local(&mut self, local: &'ast syn::Local) {
        self.approved = reviewed(local);
        visit::visit_local(self, local);
        self.approved = None;
    }

    fn visit_attribute(&mut self, attr: &'ast Attribute) {
        let position = attr.span().start();
        if self.approved != Some(position) && targets(&attr.meta) {
            self.errors.insert(format!(
                "{}:{}: keep the clippy panic rules enabled; expect clippy::expect_used with a reason on one reviewed let binding",
                self.path, position.line
            ));
        }
    }
}
