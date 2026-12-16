// SPDX-License-Identifier: MIT OR Apache-2.0
//! Brazilian accounting localization: NCM/CEST/Origem on `product.template`,
//! CFOP validation, and deterministic ICMS / ICMS-ST / IPI / PIS / COFINS / ISS calculation.

use erp_addon_l10n_br_base::digits_only;
use erp_addon_product::ProductTemplate;
use erp_sdk::prelude::*;

erp_sdk::addon!(
    name = "l10n_br_account",
    depends = ["base", "product", "account", "l10n_br_base"]
);

/// Extensão fiscal brasileira no cadastro de produtos (`product.template`).
#[extend(ProductTemplate, addon = "l10n_br_account")]
pub struct ProductTemplateBr {
    #[field(char, index = "btree_not_null", string = "NCM")]
    pub l10n_br_ncm: Option<Arc<str>>,
    #[field(char, string = "CEST")]
    pub l10n_br_cest: Option<Arc<str>>,
    #[field(
        selection,
        selection = [
            ("0", "0 - Nacional"),
            ("1", "1 - Estrangeira (Importação Direta)"),
            ("2", "2 - Estrangeira (Adquirida no Mercado Interno)"),
            ("3", "3 - Nacional (>40% e <=70% Conteúdo Importação)"),
            ("4", "4 - Nacional (Processos Produtivos Básicos)"),
            ("5", "5 - Nacional (<=40% Conteúdo Importação)"),
            ("6", "6 - Estrangeira (Importação Direta sem Similar)"),
            ("7", "7 - Estrangeira (Mercado Interno sem Similar)"),
            ("8", "8 - Nacional (>70% Conteúdo Importação)")
        ],
        default = "0",
        string = "Origem da Mercadoria"
    )]
    pub l10n_br_origem_mercadoria: Option<Arc<str>>,
}

/// Parâmetros de cálculo tributário por item (valores em centavos ou unidades monetárias f64 arredondadas a 2 casas).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BrTaxInput {
    pub base_mercadoria: f64,
    pub frete: f64,
    pub seguro: f64,
    pub outras_despesas: f64,
    pub desconto: f64,
    pub aliq_ipi: f64,
    pub aliq_icms: f64,
    pub aliq_icms_st: f64,
    pub mva_st: f64,
    pub aliq_pis: f64,
    pub aliq_cofins: f64,
    pub aliq_iss: f64,
}

/// Resultado consolidado da apuração de impostos do item.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BrTaxBreakdown {
    pub base_icms: f64,
    pub valor_icms: f64,
    pub valor_ipi: f64,
    pub base_icms_st: f64,
    pub valor_icms_st: f64,
    pub valor_pis: f64,
    pub valor_cofins: f64,
    pub valor_iss: f64,
    pub total_nota: f64,
}

#[inline]
fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// Calcula os tributos brasileiros do item seguindo a composição padrão NF-e:
/// - Base IPI / ICMS = mercadoria + frete + seguro + outras_despesas - desconto
/// - Base ICMS-ST = (base_icms + valor_ipi) * (1 + mva_st)
/// - ICMS-ST = max(0, base_icms_st * aliq_icms_st - valor_icms)
/// - Total NF = base_icms + valor_ipi + valor_icms_st
pub fn compute_item_taxes(input: BrTaxInput) -> BrTaxBreakdown {
    let base = (input.base_mercadoria + input.frete + input.seguro + input.outras_despesas
        - input.desconto)
        .max(0.0);
    let base_icms = round2(base);
    let valor_ipi = round2(base_icms * input.aliq_ipi);
    let valor_icms = round2(base_icms * input.aliq_icms);

    let (base_icms_st, valor_icms_st) = if input.aliq_icms_st > 0.0 && input.mva_st >= 0.0 {
        let b_st = round2((base_icms + valor_ipi) * (1.0 + input.mva_st));
        let v_st = round2((b_st * input.aliq_icms_st - valor_icms).max(0.0));
        (b_st, v_st)
    } else {
        (0.0, 0.0)
    };

    let valor_pis = round2(base_icms * input.aliq_pis);
    let valor_cofins = round2(base_icms * input.aliq_cofins);
    let valor_iss = round2(base_icms * input.aliq_iss);
    let total_nota = round2(base_icms + valor_ipi + valor_icms_st);

    BrTaxBreakdown {
        base_icms,
        valor_icms,
        valor_ipi,
        base_icms_st,
        valor_icms_st,
        valor_pis,
        valor_cofins,
        valor_iss,
        total_nota,
    }
}

/// Valida código NCM (8 dígitos numéricos).
pub fn is_valid_ncm(input: &str) -> bool {
    digits_only(input).len() == 8
}

/// Valida código CEST (7 dígitos numéricos).
pub fn is_valid_cest(input: &str) -> bool {
    digits_only(input).len() == 7
}

/// Valida código CFOP (4 dígitos iniciando em 1, 2, 3, 5, 6 ou 7).
pub fn is_valid_cfop(input: &str) -> bool {
    let d = digits_only(input);
    d.len() == 4
        && matches!(
            d.as_bytes()[0],
            b'1' | b'2' | b'3' | b'5' | b'6' | b'7'
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_ncm_cest_cfop() {
        assert!(is_valid_ncm("8471.30.12"));
        assert!(!is_valid_ncm("8471"));
        assert!(is_valid_cest("21.049.00"));
        assert!(!is_valid_cest("2104"));
        assert!(is_valid_cfop("5102"));
        assert!(is_valid_cfop("6.102"));
        assert!(!is_valid_cfop("4102"));
        assert!(!is_valid_cfop("510"));
    }

    #[test]
    fn computes_icms_ipi_st_and_pis_cofins() {
        let out = compute_item_taxes(BrTaxInput {
            base_mercadoria: 1000.0,
            frete: 0.0,
            seguro: 0.0,
            outras_despesas: 0.0,
            desconto: 0.0,
            aliq_ipi: 0.10,
            aliq_icms: 0.12,
            aliq_icms_st: 0.18,
            mva_st: 0.40,
            aliq_pis: 0.0165,
            aliq_cofins: 0.076,
            aliq_iss: 0.0,
        });
        assert_eq!(out.base_icms, 1000.0);
        assert_eq!(out.valor_ipi, 100.0);
        assert_eq!(out.valor_icms, 120.0);
        // base_st = (1000 + 100) * 1.40 = 1540.00; st = 1540*0.18 - 120 = 277.20 - 120 = 157.20
        assert_eq!(out.base_icms_st, 1540.0);
        assert_eq!(out.valor_icms_st, 157.2);
        assert_eq!(out.valor_pis, 16.5);
        assert_eq!(out.valor_cofins, 76.0);
        assert_eq!(out.total_nota, 1257.2);
    }
}
