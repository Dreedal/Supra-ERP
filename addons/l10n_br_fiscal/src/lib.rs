// SPDX-License-Identifier: MIT OR Apache-2.0
//! Brazilian Electronic Fiscal Documents (NF-e 55, NFC-e 65, NFS-e) and SEFAZ 44-digit access key builder.

use erp_addon_l10n_br_base::digits_only;
use erp_sdk::prelude::*;

erp_sdk::addon!(
    name = "l10n_br_fiscal",
    depends = ["base", "account", "l10n_br_base", "l10n_br_account"]
);

/// Documento Fiscal Eletrônico (`l10n_br.fiscal.document`).
#[model(
    name = "l10n_br.fiscal.document",
    description = "Documento Fiscal Eletrônico (DF-e)",
    order = "id desc",
    company_access = direct(field = "company_id", branch = "exact", empty = "deny")
)]
pub struct L10nBrFiscalDocument {
    #[field(char, required = true, string = "Referência")]
    pub name: Option<Arc<str>>,
    #[field(
        selection,
        selection = [
            ("55", "55 - NF-e"),
            ("65", "65 - NFC-e"),
            ("nfse", "NFS-e Nacional")
        ],
        default = "55",
        required = true,
        string = "Modelo"
    )]
    pub modelo: Option<Arc<str>>,
    #[field(
        selection,
        selection = [
            ("1", "1 - Produção"),
            ("2", "2 - Homologação")
        ],
        default = "2",
        required = true,
        string = "Ambiente SEFAZ"
    )]
    pub ambiente: Option<Arc<str>>,
    #[field(integer, default = 1, required = true, string = "Série")]
    pub serie: Option<i32>,
    #[field(integer, default = 1, required = true, string = "Número")]
    pub numero: Option<i32>,
    #[field(char, index = "btree_not_null", string = "Chave de Acesso")]
    pub chave_acesso: Option<Arc<str>>,
    #[field(char, string = "Protocolo de Autorização")]
    pub protocolo: Option<Arc<str>>,
    #[field(
        selection,
        selection = [
            ("draft", "Rascunho"),
            ("signed", "Assinada"),
            ("transmitted", "Transmitida"),
            ("authorized", "Autorizada"),
            ("cancelled", "Cancelada"),
            ("denied", "Denegada")
        ],
        default = "draft",
        required = true,
        string = "Situação"
    )]
    pub state: Option<Arc<str>>,
    #[field(many2one, comodel = "res.partner", string = "Destinatário")]
    pub partner_id: Option<RecId>,
    #[field(many2one, comodel = "account.move", string = "Fatura / Lançamento")]
    pub move_id: Option<RecId>,
    #[field(many2one, comodel = "res.company", required = true, string = "Empresa")]
    pub company_id: Option<RecId>,
    #[field(float, default = 0.0, string = "Valor Total")]
    pub valor_total: f64,
    #[field(text, string = "XML Autorizado")]
    pub xml_autorizado: Option<Arc<str>>,
}

/// Parâmetros para composição da Chave de Acesso SEFAZ (44 dígitos).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChaveAcessoParams<'a> {
    pub uf_ibge: u8,
    pub aamm: &'a str,
    pub cnpj: &'a str,
    pub modelo: u8,
    pub serie: u16,
    pub numero: u32,
    pub tp_emis: u8,
    pub codigo_numerico: u32,
}

/// Calcula o dígito verificador (módulo 11, pesos 2..9 da direita para a esquerda) dos 43 primeiros dígitos.
pub fn compute_chave_dv(base43: &str) -> Option<u8> {
    if base43.len() != 43 || !base43.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let mut sum: u32 = 0;
    let mut weight: u32 = 2;
    for b in base43.bytes().rev() {
        let digit = (b - b'0') as u32;
        sum += digit * weight;
        weight = if weight == 9 { 2 } else { weight + 1 };
    }
    let rem = sum % 11;
    Some(if rem == 0 || rem == 1 { 0 } else { (11 - rem) as u8 })
}

/// Monta e valida a Chave de Acesso de 44 dígitos conforme Manual de Orientação do Contribuinte (MOC NF-e).
pub fn build_chave_acesso(p: ChaveAcessoParams<'_>) -> Result<String, &'static str> {
    let aamm = digits_only(p.aamm);
    let cnpj = digits_only(p.cnpj);
    if !(11..=53).contains(&p.uf_ibge) {
        return Err("UF IBGE inválida");
    }
    if aamm.len() != 4 {
        return Err("AAMM deve ter 4 dígitos");
    }
    if cnpj.len() != 14 {
        return Err("CNPJ deve ter 14 dígitos");
    }
    if !matches!(p.modelo, 55 | 65) {
        return Err("Modelo deve ser 55 (NF-e) ou 65 (NFC-e)");
    }
    if !(1..=9).contains(&p.tp_emis) {
        return Err("tpEmis deve estar entre 1 e 9");
    }
    let base43 = format!(
        "{:02}{aamm}{cnpj}{:02}{:03}{:09}{}{:08}",
        p.uf_ibge,
        p.modelo,
        p.serie % 1000,
        p.numero % 1_000_000_000,
        p.tp_emis,
        p.codigo_numerico % 100_000_000,
    );
    let dv = compute_chave_dv(&base43).ok_or("Falha ao calcular DV da chave")?;
    Ok(format!("{base43}{dv}"))
}

/// Valida uma Chave de Acesso de 44 dígitos verificando formato e dígito verificador módulo 11.
pub fn is_valid_chave_acesso(chave: &str) -> bool {
    let d = digits_only(chave);
    if d.len() != 44 {
        return false;
    }
    let Some(expected_dv) = compute_chave_dv(&d[..43]) else {
        return false;
    };
    (d.as_bytes()[43] - b'0') == expected_dv
}

/// Dados mínimos de item para geração do XML NF-e 4.00 (`<det>`).
#[derive(Debug, Clone, Copy)]
pub struct NfeItemXml<'a> {
    pub n_item: usize,
    pub c_prod: &'a str,
    pub x_prod: &'a str,
    pub ncm: &'a str,
    pub cfop: &'a str,
    pub u_com: &'a str,
    pub q_com: f64,
    pub v_un_com: f64,
    pub v_prod: f64,
    pub v_icms: f64,
}

/// Gera o XML NF-e layout 4.00 (`<NFe xmlns="http://www.portalfiscal.inf.br/nfe">`) pronto para assinatura A1.
pub fn build_nfe_xml(
    chave: &str,
    ambiente: &str,
    serie: i32,
    numero: i32,
    emit_cnpj: &str,
    emit_nome: &str,
    dest_doc: &str,
    dest_nome: &str,
    itens: &[NfeItemXml<'_>],
) -> Result<String, &'static str> {
    if !is_valid_chave_acesso(chave) {
        return Err("Chave de acesso inválida para geração do XML NF-e");
    }
    if itens.is_empty() {
        return Err("NF-e deve conter ao menos um item");
    }
    let cuf = &chave[0..2];
    let cnf = &chave[35..43];
    let cdv = &chave[43..44];
    let emit_cnpj_d = digits_only(emit_cnpj);
    let dest_d = digits_only(dest_doc);
    let dest_tag = if dest_d.len() == 11 { "CPF" } else { "CNPJ" };

    let mut dets = String::new();
    let mut v_nf = 0.0_f64;
    let mut v_icms_tot = 0.0_f64;
    for it in itens {
        v_nf += it.v_prod;
        v_icms_tot += it.v_icms;
        dets.push_str(&format!(
            "<det nItem=\"{n}\"><prod><cProd>{cp}</cProd><xProd>{xp}</xProd><NCM>{ncm}</NCM><CFOP>{cfop}</CFOP><uCom>{uc}</uCom><qCom>{qc:.4}</qCom><vUnCom>{vu:.4}</vUnCom><vProd>{vp:.2}</vProd></prod><imposto><ICMS><ICMS00><orig>0</orig><CST>00</CST><vICMS>{vi:.2}</vICMS></ICMS00></ICMS></imposto></det>",
            n = it.n_item,
            cp = it.c_prod,
            xp = it.x_prod,
            ncm = digits_only(it.ncm),
            cfop = digits_only(it.cfop),
            uc = it.u_com,
            qc = it.q_com,
            vu = it.v_un_com,
            vp = it.v_prod,
            vi = it.v_icms,
        ));
    }

    Ok(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><NFe xmlns=\"http://www.portalfiscal.inf.br/nfe\"><infNFe Id=\"NFe{chave}\" versao=\"4.00\"><ide><cUF>{cuf}</cUF><cNF>{cnf}</cNF><mod>55</mod><serie>{serie}</serie><nNF>{numero}</nNF><tpNF>1</tpNF><tpAmb>{ambiente}</tpAmb><cDV>{cdv}</cDV></ide><emit><CNPJ>{emit_cnpj_d}</CNPJ><xNome>{emit_nome}</xNome></emit><dest><{dest_tag}>{dest_d}</{dest_tag}><xNome>{dest_nome}</xNome></dest>{dets}<total><ICMSTot><vProd>{v_nf:.2}</vProd><vICMS>{v_icms_tot:.2}</vICMS><vNF>{v_nf:.2}</vNF></ICMSTot></total></infNFe></NFe>"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_and_validates_nfe_chave_acesso() {
        let chave = build_chave_acesso(ChaveAcessoParams {
            uf_ibge: 35,
            aamm: "2612",
            cnpj: "11.222.333/0001-81",
            modelo: 55,
            serie: 1,
            numero: 42,
            tp_emis: 1,
            codigo_numerico: 12345678,
        })
        .expect("chave válida");

        assert_eq!(chave.len(), 44);
        assert!(is_valid_chave_acesso(&chave));

        // Corrompe último dígito verificador
        let mut tampered = chave.clone();
        let last = if tampered.ends_with('0') { '1' } else { '0' };
        tampered.pop();
        tampered.push(last);
        assert!(!is_valid_chave_acesso(&tampered));
    }

    #[test]
    fn rejects_invalid_chave_params() {
        let err = build_chave_acesso(ChaveAcessoParams {
            uf_ibge: 99,
            aamm: "2612",
            cnpj: "11222333000181",
            modelo: 55,
            serie: 1,
            numero: 1,
            tp_emis: 1,
            codigo_numerico: 1,
        });
        assert!(err.is_err());
    }

    #[test]
    fn builds_nfe_400_xml() {
        let chave = build_chave_acesso(ChaveAcessoParams {
            uf_ibge: 35,
            aamm: "2612",
            cnpj: "11.222.333/0001-81",
            modelo: 55,
            serie: 1,
            numero: 100,
            tp_emis: 1,
            codigo_numerico: 87654321,
        })
        .unwrap();
        let xml = build_nfe_xml(
            &chave,
            "2",
            1,
            100,
            "11.222.333/0001-81",
            "SUPRA ERP LTDA",
            "529.982.247-25",
            "Cliente Teste",
            &[NfeItemXml {
                n_item: 1,
                c_prod: "SKU001",
                x_prod: "Notebook Corporativo",
                ncm: "8471.30.12",
                cfop: "5102",
                u_com: "UN",
                q_com: 2.0,
                v_un_com: 2500.0,
                v_prod: 5000.0,
                v_icms: 600.0,
            }],
        )
        .expect("xml válido");
        assert!(xml.contains(&format!("Id=\"NFe{chave}\"")));
        assert!(xml.contains("versao=\"4.00\""));
        assert!(xml.contains("<NCM>84713012</NCM>"));
        assert!(xml.contains("<vNF>5000.00</vNF>"));
    }
}
