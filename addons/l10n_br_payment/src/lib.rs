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
    order = "id desc"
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
}
