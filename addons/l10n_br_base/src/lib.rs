// SPDX-License-Identifier: MIT OR Apache-2.0
//! Brazilian localization base: CNPJ/CPF validation, fiscal regime (CRT), IE/IM, CNAE and IBGE codes.

erp_sdk::addon!(name = "l10n_br_base", depends = ["base"]);

/// Código de Regime Tributário (CRT) conforme layout NF-e/SPED.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegimeTributario {
    SimplesNacional = 1,
    SimplesExcessoSublimite = 2,
    RegimeNormal = 3,
    Mei = 4,
}

/// Remove caracteres não numéricos de um documento brasileiro.
pub fn digits_only(input: &str) -> String {
    input.chars().filter(char::is_ascii_digit).collect()
}

/// Valida CPF (11 dígitos numéricos com dígitos verificadores módulo 11).
pub fn is_valid_cpf(input: &str) -> bool {
    let d: Vec<u32> = digits_only(input)
        .chars()
        .filter_map(|c| c.to_digit(10))
        .collect();
    if d.len() != 11 || d.iter().all(|&x| x == d[0]) {
        return false;
    }
    let calc_digit = |slice: &[u32], start_weight: u32| -> u32 {
        let sum: u32 = slice
            .iter()
            .enumerate()
            .map(|(i, &val)| val * (start_weight - i as u32))
            .sum();
        let rem = (sum * 10) % 11;
        if rem >= 10 { 0 } else { rem }
    };
    calc_digit(&d[..9], 10) == d[9] && calc_digit(&d[..10], 11) == d[10]
}

/// Valida CNPJ (14 dígitos numéricos com dígitos verificadores módulo 11).
pub fn is_valid_cnpj(input: &str) -> bool {
    let d: Vec<u32> = digits_only(input)
        .chars()
        .filter_map(|c| c.to_digit(10))
        .collect();
    if d.len() != 14 || d.iter().all(|&x| x == d[0]) {
        return false;
    }
    const W1: [u32; 12] = [5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2];
    const W2: [u32; 13] = [6, 5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2];
    let calc = |slice: &[u32], weights: &[u32]| -> u32 {
        let sum: u32 = slice.iter().zip(weights).map(|(&a, &b)| a * b).sum();
        let rem = sum % 11;
        if rem < 2 { 0 } else { 11 - rem }
    };
    calc(&d[..12], &W1) == d[12] && calc(&d[..13], &W2) == d[13]
}

/// Valida código IBGE de município (7 dígitos numéricos, UF entre 11 e 53).
pub fn is_valid_ibge_municipio(input: &str) -> bool {
    let d = digits_only(input);
    if d.len() != 7 {
        return false;
    }
    let uf: u32 = d[..2].parse().unwrap_or(0);
    (11..=53).contains(&uf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_cpf() {
        assert!(is_valid_cpf("529.982.247-25"));
        assert!(!is_valid_cpf("111.111.111-11"));
        assert!(!is_valid_cpf("529.982.247-20"));
        assert!(!is_valid_cpf("12345"));
    }

    #[test]
    fn validates_cnpj() {
        assert!(is_valid_cnpj("11.222.333/0001-81"));
        assert!(!is_valid_cnpj("00.000.000/0000-00"));
        assert!(!is_valid_cnpj("11.222.333/0001-80"));
    }

    #[test]
    fn validates_ibge_code() {
        assert!(is_valid_ibge_municipio("3550308")); // São Paulo
        assert!(!is_valid_ibge_municipio("9900001"));
        assert!(!is_valid_ibge_municipio("35503"));
    }
}
