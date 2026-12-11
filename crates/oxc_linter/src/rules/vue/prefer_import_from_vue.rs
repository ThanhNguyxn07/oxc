use oxc_diagnostics::OxcDiagnostic;
use oxc_macros::declare_oxc_lint;
use oxc_span::Span;

use crate::{
    context::LintContext,
    module_record::{ExportEntry, ExportImportName, ImportEntry, ImportImportName},
    rule::Rule,
};

fn prefer_import_from_vue_diagnostic(span: Span) -> OxcDiagnostic {
    OxcDiagnostic::warn("Use imports from `vue` instead of `@vue/*`.").with_label(span)
}

#[derive(Debug, Default, Clone)]
pub struct PreferImportFromVue;

declare_oxc_lint!(
    /// ### What it does
    ///
    /// Enforce imports from `vue` instead of `@vue/*`.
    ///
    /// ### Why is this bad?
    ///
    /// Imports from the following modules are almost always wrong. You should import from vue instead.
    /// - `@vue/runtime-dom`
    /// - `@vue/runtime-core`
    /// - `@vue/reactivity`
    /// - `@vue/shared`
    ///
    /// ### Examples
    ///
    /// Examples of **incorrect** code for this rule:
    /// ```js
    /// import { createApp } from '@vue/runtime-dom'
    /// import { Component } from '@vue/runtime-core'
    /// import { ref } from '@vue/reactivity'
    /// ```
    ///
    /// Examples of **correct** code for this rule:
    /// ```js
    /// import { createApp, ref, Component } from 'vue'
    /// ```
    PreferImportFromVue,
    vue,
    correctness,
    recommended,
    fix,
    version = "1.20.0",
    short_description = "Enforce imports from `vue` instead of `@vue/*`.",
);

const VUE_MODULES: &[&str; 4] =
    &["@vue/reactivity", "@vue/runtime-core", "@vue/runtime-dom", "@vue/shared"];

// `vue` re-exports only these names from `@vue/shared`.
const VUE_SHARED_EXPORTS: &[&str; 7] = &[
    "camelize",
    "capitalize",
    "normalizeClass",
    "normalizeProps",
    "normalizeStyle",
    "toDisplayString",
    "toHandlerKey",
];

fn is_vue_export(module: &str, name: Option<&str>) -> bool {
    module != "@vue/shared" || name.is_some_and(|name| VUE_SHARED_EXPORTS.contains(&name))
}

fn import_name(entry: &ImportEntry) -> Option<&str> {
    match &entry.import_name {
        ImportImportName::Name(name) => Some(name.name()),
        _ => None,
    }
}

fn export_name(entry: &ExportEntry) -> Option<&str> {
    match &entry.import_name {
        ExportImportName::Name(name) => Some(name.name()),
        _ => None,
    }
}
impl Rule for PreferImportFromVue {
    fn run_once(&self, ctx: &LintContext) {
        let records = ctx.module_record();

        for entry in &records.import_entries {
            let module = entry.module_request.name();
            if !VUE_MODULES.contains(&module) || !is_vue_export(module, import_name(entry)) {
                continue;
            }
            let diagnostic = prefer_import_from_vue_diagnostic(entry.module_request.span);
            if records
                .import_entries
                .iter()
                .filter(|other| other.module_request.span == entry.module_request.span)
                .all(|other| is_vue_export(module, import_name(other)))
            {
                ctx.diagnostic_with_fix(diagnostic, |fixer| {
                    fixer.replace(entry.module_request.span, "'vue'".to_string())
                });
            } else {
                ctx.diagnostic(diagnostic);
            }
        }

        for entry in &records.indirect_export_entries {
            let Some(name) = &entry.module_request else {
                continue;
            };
            if !VUE_MODULES.contains(&name.name())
                || !is_vue_export(name.name(), export_name(entry))
            {
                continue;
            }
            let diagnostic = prefer_import_from_vue_diagnostic(name.span);
            if records
                .indirect_export_entries
                .iter()
                .filter(|other| other.module_request.as_ref().is_some_and(|o| o.span == name.span))
                .all(|other| is_vue_export(name.name(), export_name(other)))
            {
                ctx.diagnostic_with_fix(diagnostic, |fixer| {
                    fixer.replace(name.span, "'vue'".to_string())
                });
            } else {
                ctx.diagnostic(diagnostic);
            }
        }

        for entry in &records.star_export_entries {
            let Some(name) = &entry.module_request else {
                continue;
            };
            if VUE_MODULES.contains(&name.name.as_str()) {
                ctx.diagnostic_with_fix(prefer_import_from_vue_diagnostic(name.span), |fixer| {
                    fixer.replace(name.span, "'vue'".to_string())
                });
            }
        }
    }

    fn should_run(&self, ctx: &crate::context::ContextHost) -> bool {
        !ctx.source_type().is_typescript_definition()
    }
}

#[test]
fn test() {
    use std::path::PathBuf;

    use crate::tester::Tester;

    let pass = vec![
        ("import { createApp } from 'vue'", None, None, None),
        ("import { ref, reactive } from '@vue/composition-api'", None, None, None),
        ("export { createApp } from 'vue'", None, None, None),
        ("export * from 'vue'", None, None, None),
        ("import Foo from 'foo'", None, None, None),
        ("import { escapeHtml, isArray } from '@vue/shared'", None, None, None),
        ("export { isArray } from '@vue/shared'", None, None, None),
        (
            "import { createApp } from 'vue'
			    export { createApp }",
            None,
            None,
            None,
        ),
        (
            "import { unknown } from '@vue/runtime-dom'",
            None,
            None,
            Some(PathBuf::from("test.d.ts")),
        ),
    ];

    let fail = vec![
        ("import { createApp } from '@vue/runtime-dom'", None, None, None),
        ("import { computed } from '@vue/runtime-core'", None, None, None),
        ("import { computed } from '@vue/reactivity'", None, None, None),
        ("import { normalizeClass } from '@vue/shared'", None, None, None),
        ("import { normalizeClass, isArray } from '@vue/shared'", None, None, None),
        ("import { unknown } from '@vue/reactivity'", None, None, None),
        ("import { unknown } from '@vue/runtime-dom'", None, None, None),
        ("import * as Foo from '@vue/reactivity'", None, None, None),
        ("import * as Foo from '@vue/runtime-dom'", None, None, None),
        ("export * from '@vue/reactivity'", None, None, None),
        ("export * from '@vue/runtime-dom'", None, None, None),
        ("export { computed } from '@vue/reactivity'", None, None, None),
        ("export { computed } from '@vue/runtime-dom'", None, None, None),
        ("export { unknown } from '@vue/reactivity'", None, None, None),
        ("export { unknown } from '@vue/runtime-dom'", None, None, None),
        ("import unknown from '@vue/reactivity'", None, None, None),
        ("import unknown from '@vue/runtime-dom'", None, None, None),
    ];

    let fix = vec![
        ("import { createApp } from '@vue/runtime-dom'", "import { createApp } from 'vue'", None),
        ("import { computed } from '@vue/runtime-core'", "import { computed } from 'vue'", None),
        ("import { computed } from '@vue/reactivity'", "import { computed } from 'vue'", None),
        (
            "import { normalizeClass } from '@vue/shared'",
            "import { normalizeClass } from 'vue'",
            None,
        ),
        ("import { unknown } from '@vue/runtime-dom'", "import { unknown } from 'vue'", None),
        ("import * as Foo from '@vue/runtime-dom'", "import * as Foo from 'vue'", None),
        ("export { computed } from '@vue/reactivity'", "export { computed } from 'vue'", None),
        ("export { computed } from '@vue/runtime-dom'", "export { computed } from 'vue'", None),
        ("import unknown from '@vue/runtime-dom'", "import unknown from 'vue'", None),
        (
            "import { normalizeClass, isArray } from '@vue/shared'",
            "import { normalizeClass, isArray } from '@vue/shared'",
            None,
        ),
    ];
    Tester::new(PreferImportFromVue::NAME, PreferImportFromVue::PLUGIN, pass, fail)
        .expect_fix(fix)
        .test_and_snapshot();
}
