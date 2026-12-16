// SPDX-License-Identifier: MIT OR Apache-2.0
//! SUPRA Clean Canvas: database-wide appearance owned by the `supra_brand` addon.
//! Registered declaratively via [`erp_sdk::theme_declaration!`] under General Settings -> Themes.

erp_sdk::addon!(name = "supra_brand", depends = ["base", "web"]);

erp_sdk::theme_declaration!(
    id: "supra-clean",
    name: "SUPRA Clean Canvas",
    description: "Tema executivo SUPRA com canvas limpo, tipografia precisa e alto contraste.",
    stylesheet: "static/src/theme.css",
    shell: erp_sdk::theme::ThemeShell::OfficeSidebar,
    preview_colors: ["#171717", "#fafafa", "#ffffff"],
);

#[cfg(test)]
mod tests {
    #[test]
    fn supra_clean_theme_declaration_is_valid() {
        let decl = erp_sdk::theme::THEME_CONTRIBUTIONS
            .iter()
            .find(|d| d.id == "supra-clean")
            .expect("supra-clean theme declaration must be registered");
        decl.validate().unwrap();
        assert_eq!(decl.addon.name, "supra_brand");
        assert_eq!(decl.name, "SUPRA Clean Canvas");
        assert_eq!(
            decl.stylesheet_url(),
            "/supra_brand/static/src/theme.css"
        );
        assert_eq!(decl.shell, erp_sdk::theme::ThemeShell::OfficeSidebar);
    }
}
