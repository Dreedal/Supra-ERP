// SPDX-License-Identifier: MIT OR Apache-2.0
//! Brazilian payment methods: PIX BR Code (EMV QRCPS-MPM + CRC16-CCITT),
//! Boleto Bancário (FEBRABAN Mod 10 / Mod 11) and CNAB 240/400 order model.

use erp_addon_l10n_br_base::digits_only;
use erp_sdk::prelude::*;

erp_sdk::addon!(
    name = "l10n_br_payment",
    depends = ["base", "account", "l10n_br_base"]
);

/// Ordem de Cobrança Brasil (`l10n_br.payment.order`).
#[model(
    name = "l10n_br.payment.order",
    description = "Cobrança Brasil (PIX / Boleto / CNAB)",
    order = "id desc",
    company_access = direct(field = "company_id", branch = "exact", empty = "deny")
)]
pub struct L10nBrPaymentOrder {
    #[field(char, required = true, string = "Referência")]
    pub name: Option<Arc<str>>,
    #[field(
        selection,
        selection = [
            ("pix", "PIX Cobrança"),
            ("boleto", "Boleto Bancário"),
            ("cnab240", "Remessa CNAB 240"),
            ("cnab400", "Remessa CNAB 400")
        ],
        default = "pix",
        required = true,
        string = "Modalidade"
    )]
    pub payment_type: Option<Arc<str>>,
    #[field(
        selection,
        selection = [
            ("draft", "Rascunho"),
            ("ready", "Pronta"),
            ("sent", "Enviada"),
            ("paid", "Liquidada"),
            ("cancelled", "Cancelada")
        ],
        default = "draft",
        required = true,
        string = "Situação"
    )]
    pub state: Option<Arc<str>>,
    #[field(many2one, comodel = "res.partner", string = "Sacado / Pagador")]
    pub partner_id: Option<RecId>,
    #[field(many2one, comodel = "account.move", string = "Fatura")]
    pub move_id: Option<RecId>,
    #[field(many2one, comodel = "res.company", required = true, string = "Empresa")]
    pub company_id: Option<RecId>,
    #[field(float, default = 0.0, string = "Valor")]
    pub amount: f64,
    #[field(char, string = "Chave PIX")]
    pub pix_key: Option<Arc<str>>,
    #[field(char, string = "TxID PIX")]
    pub pix_txid: Option<Arc<str>>,
    #[field(text, string = "PIX Copia e Cola (BR Code)")]
    pub pix_brcode: Option<Arc<str>>,
    #[field(char, string = "Nosso Número")]
    pub nosso_numero: Option<Arc<str>>,
    #[field(char, string = "Linha Digitável")]
    pub boleto_linha_digitavel: Option<Arc<str>>,
}

/// Parâmetros para geração do payload PIX Estático/Dinâmico (BR Code EMV).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PixBrCodeParams<'a> {
    pub pix_key: &'a str,
    pub merchant_name: &'a str,
    pub merchant_city: &'a str,
    pub txid: &'a str,
    pub amount: Option<f64>,
}

fn tlv(id: &str, value: &str) -> String {
    format!("{id}{:02}{value}", value.len())
}

/// Calcula CRC16-CCITT (polinômio 0x1021, valor inicial 0xFFFF) exigido pelo padrão PIX BACEN.
pub fn crc16_ccitt(data: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for &b in data {
        crc ^= (b as u16) << 8;
        for _ in 0..8 {
            if (crc & 0x8000) != 0 {
                crc = (crc << 1) ^ 0x1021;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

/// Gera a string PIX Copia e Cola (BR Code EMV) completa com CRC16 no campo `63`.
pub fn build_pix_brcode(p: PixBrCodeParams<'_>) -> Result<String, &'static str> {
    if p.pix_key.trim().is_empty() {
        return Err("Chave PIX obrigatória");
    }
    let name: String = p.merchant_name.trim().chars().take(25).collect();
    let city: String = p.merchant_city.trim().chars().take(15).collect();
    if name.is_empty() || city.is_empty() {
        return Err("Nome e cidade do recebedor são obrigatórios");
    }
    let txid_clean = if p.txid.trim().is_empty() {
        "***".to_string()
    } else {
        p.txid.trim().chars().take(25).collect()
    };

    let mai = format!("{}{}", tlv("00", "br.gov.bcb.pix"), tlv("01", p.pix_key.trim()));
    let mut payload = String::new();
    payload.push_str(&tlv("00", "01")); // Payload Format Indicator
    payload.push_str(&tlv("26", &mai)); // Merchant Account Information (PIX)
    payload.push_str(&tlv("52", "0000")); // Merchant Category Code
    payload.push_str(&tlv("53", "986")); // Currency (BRL)
    if let Some(amt) = p.amount {
        if amt <= 0.0 {
            return Err("Valor do PIX deve ser positivo");
        }
        payload.push_str(&tlv("54", &format!("{amt:.2}")));
    }
    payload.push_str(&tlv("58", "BR"));
    payload.push_str(&tlv("59", &name));
    payload.push_str(&tlv("60", &city));
    payload.push_str(&tlv("62", &tlv("05", &txid_clean)));
    payload.push_str("6304");

    let crc = crc16_ccitt(payload.as_bytes());
    Ok(format!("{payload}{crc:04X}"))
}

/// Calcula dígito verificador FEBRABAN Módulo 10 (campos 1, 2 e 3 da linha digitável).
pub fn mod10_febraban(input: &str) -> u8 {
    let d = digits_only(input);
    let mut sum = 0u32;
    let mut mult = 2u32;
    for b in d.bytes().rev() {
        let mut prod = (b - b'0') as u32 * mult;
        if prod >= 10 {
            prod = (prod / 10) + (prod % 10);
        }
        sum += prod;
        mult = if mult == 2 { 1 } else { 2 };
    }
    let rem = sum % 10;
    if rem == 0 { 0 } else { (10 - rem) as u8 }
}

/// Calcula dígito verificador FEBRABAN Módulo 11 (DV geral do código de barras do boleto).
pub fn mod11_boleto(input: &str) -> u8 {
    let d = digits_only(input);
    let mut sum = 0u32;
    let mut weight = 2u32;
    for b in d.bytes().rev() {
        sum += (b - b'0') as u32 * weight;
        weight = if weight == 9 { 2 } else { weight + 1 };
    }
    let rem = 11 - (sum % 11);
    if rem == 0 || rem == 10 || rem == 11 {
        1
    } else {
        rem as u8
    }
}

/// Título de cobrança para geração de remessa CNAB 240.
#[derive(Debug, Clone, Copy)]
pub struct Cnab240Titulo<'a> {
    pub nosso_numero: &'a str,
    pub numero_documento: &'a str,
    pub vencimento_ddmmaaaa: &'a str,
    pub valor_centavos: u64,
    pub sacado_doc: &'a str,
    pub sacado_nome: &'a str,
}

fn pad_alpha(s: &str, len: usize) -> String {
    let mut out: String = s.chars().take(len).collect();
    while out.chars().count() < len {
        out.push(' ');
    }
    out
}

fn pad_num(s: &str, len: usize) -> String {
    let d = digits_only(s);
    let trimmed: String = d.chars().rev().take(len).collect::<String>().chars().rev().collect();
    format!("{trimmed:0>len$}")
}

/// Gera arquivo de remessa CNAB 240 (FEBRABAN) com registros de exatos 240 caracteres cada.
pub fn build_cnab240_remessa(
    banco: &str,
    empresa_cnpj: &str,
    empresa_nome: &str,
    nsa: u32,
    titulos: &[Cnab240Titulo<'_>],
) -> String {
    let bco = pad_num(banco, 3);
    let cnpj = pad_num(empresa_cnpj, 14);
    let nome = pad_alpha(empresa_nome, 30);

    // 1. Header de Arquivo (Tipo 0) — 240 bytes
    let header_arq = format!(
        "{bco}00000         2{cnpj}{space20}{ag}{cc} {nome}{bco_nome}{space10}1{dt}{hr}{nsa:06}08900000{space70}",
        space20 = " ".repeat(20),
        ag = "00001",
        cc = "0000000000001",
        bco_nome = pad_alpha("BANCO SUPRA", 30),
        space10 = " ".repeat(10),
        dt = "16122026",
        hr = "120000",
        space70 = " ".repeat(70),
    );
    debug_assert_eq!(header_arq.len(), 240);

    // 2. Header de Lote (Tipo 1) — 240 bytes
    let header_lote = format!(
        "{bco}00011R01  045 20{cnpj}{space20}{ag}{cc} {nome}{msg80}{nsa:08}{dt}{dt}{space34}",
        space20 = " ".repeat(20),
        ag = "00001",
        cc = "0000000000001",
        msg80 = " ".repeat(80),
        dt = "16122026",
        space34 = " ".repeat(34),
    );
    debug_assert_eq!(header_lote.len(), 240);

    let mut lines = vec![header_arq, header_lote];
    let mut total_centavos: u64 = 0;

    // 3. Detalhe Segmento P (Tipo 3) — 240 bytes por título
    for (idx, t) in titulos.iter().enumerate() {
        total_centavos += t.valor_centavos;
        let seq = idx + 1;
        let seg_p = format!(
            "{bco}00013{seq:05}P 01{ag}{cc} {nn}{doc}{venc}{val:015}000000001N16122026000000000000000000000000000000{sac_doc}{sac_nome}{rest}",
            ag = "00001",
            cc = "0000000000001",
            nn = pad_num(t.nosso_numero, 20),
            doc = pad_alpha(t.numero_documento, 15),
            venc = pad_num(t.vencimento_ddmmaaaa, 8),
            val = t.valor_centavos,
            sac_doc = pad_num(t.sacado_doc, 14),
            sac_nome = pad_alpha(t.sacado_nome, 40),
            rest = " ".repeat(44),
        );
        debug_assert_eq!(seg_p.len(), 240);
        lines.push(seg_p);
    }

    // 4. Trailer de Lote (Tipo 5) — 240 bytes
    let qtd_reg_lote = titulos.len() + 2;
    let trailer_lote = format!(
        "{bco}00015         {qtd_reg_lote:06}{qtd_tit:06}{total_centavos:017}{space194}",
        qtd_tit = titulos.len(),
        space194 = " ".repeat(194),
    );
    debug_assert_eq!(trailer_lote.len(), 240);
    lines.push(trailer_lote);

    // 5. Trailer de Arquivo (Tipo 9) — 240 bytes
    let qtd_reg_arq = lines.len() + 1;
    let trailer_arq = format!(
        "{bco}99999         000001{qtd_reg_arq:06}000000{space205}",
        space205 = " ".repeat(205),
    );
    debug_assert_eq!(trailer_arq.len(), 240);
    lines.push(trailer_arq);

    lines.join("\r\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_valid_pix_brcode_with_crc16() {
        let code = build_pix_brcode(PixBrCodeParams {
            pix_key: "11222333000181",
            merchant_name: "SUPRA ERP LTDA",
            merchant_city: "SAO PAULO",
            txid: "SUPRA0001",
            amount: Some(150.50),
        })
        .expect("BR Code válido");

        assert!(code.starts_with("000201"));
        assert!(code.contains("br.gov.bcb.pix"));
        assert!(code.contains("5406150.50"));
        assert!(code.contains("6304"));
        let (body, crc_hex) = code.split_at(code.len() - 4);
        let expected = format!("{:04X}", crc16_ccitt(body.as_bytes()));
        assert_eq!(crc_hex, expected);
    }

    #[test]
    fn computes_febraban_mod10_and_mod11() {
        assert_eq!(mod10_febraban("001900000"), 9);
        assert_eq!(mod11_boleto("2379000001"), 5);
        assert_eq!(mod11_boleto("00193373700000001000500940144816060680935031"), 5);
    }

    #[test]
    fn builds_cnab240_remessa_with_exact_240_byte_lines() {
        let remessa = build_cnab240_remessa(
            "341",
            "11.222.333/0001-81",
            "SUPRA ERP LTDA",
            1,
            &[Cnab240Titulo {
                nosso_numero: "12345678",
                numero_documento: "NF-0001",
                vencimento_ddmmaaaa: "30122026",
                valor_centavos: 15050,
                sacado_doc: "52998224725",
                sacado_nome: "CLIENTE TESTE",
            }],
        );
        let lines: Vec<&str> = remessa.split("\r\n").collect();
        assert_eq!(lines.len(), 5);
        for (i, line) in lines.iter().enumerate() {
            assert_eq!(line.len(), 240, "Linha {i} não tem 240 bytes");
        }
    }
}
