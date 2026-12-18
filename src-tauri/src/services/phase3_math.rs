use crate::error::AppError;

pub const MILLI_DZD_PER_DZD: i64 = 1_000;
const BPS_PER_WHOLE: i64 = 10_000;

pub fn tobacco_carton_cigarettes(
    cartons: i64,
    packs_per_carton: i64,
    cigarettes_per_pack: i64,
) -> Result<i64, AppError> {
    if cartons <= 0 || packs_per_carton <= 0 || cigarettes_per_pack <= 0 {
        return Err(AppError::validation(
            "Tobacco purchase quantities and conversions must be positive.",
        ));
    }
    cartons
        .checked_mul(packs_per_carton)
        .and_then(|packs| packs.checked_mul(cigarettes_per_pack))
        .ok_or_else(|| AppError::validation("Tobacco quantity is outside the supported range."))
}

pub fn tobacco_sale_cigarettes(
    quantity: i64,
    cigarettes_per_sale_unit: i64,
) -> Result<i64, AppError> {
    if quantity <= 0 || cigarettes_per_sale_unit <= 0 {
        return Err(AppError::validation(
            "Tobacco sale quantities and conversions must be positive.",
        ));
    }
    quantity
        .checked_mul(cigarettes_per_sale_unit)
        .ok_or_else(|| AppError::validation("Tobacco quantity is outside the supported range."))
}

pub fn nuts_grams(quantity: i64, unit: &str) -> Result<i64, AppError> {
    if quantity <= 0 {
        return Err(AppError::validation("Nuts quantity must be positive."));
    }
    match unit {
        "gram" => Ok(quantity),
        "kilogram" => quantity
            .checked_mul(1_000)
            .ok_or_else(|| AppError::validation("Nuts quantity is outside the supported range.")),
        _ => Err(AppError::validation("Nuts quantity unit is invalid.")),
    }
}

/// Parses a decimal kilogram quantity to integer grams without floating point.
pub fn parse_nuts_kilograms_to_grams(value: &str) -> Result<i64, AppError> {
    let value = value.trim();
    let mut parts = value.split('.');
    let whole = parts.next().unwrap_or_default();
    let fraction = parts.next();
    if parts.next().is_some() || whole.is_empty() || !whole.bytes().all(|b| b.is_ascii_digit()) {
        return Err(AppError::validation(
            "Kilogram quantity must be a positive decimal with up to three places.",
        ));
    }
    let whole = whole
        .parse::<i64>()
        .map_err(|_| AppError::validation("Kilogram quantity is outside the supported range."))?;
    let grams_fraction = match fraction {
        None => 0,
        Some(digits)
            if !digits.is_empty()
                && digits.len() <= 3
                && digits.bytes().all(|b| b.is_ascii_digit()) =>
        {
            let parsed = digits
                .parse::<i64>()
                .map_err(|_| AppError::validation("Kilogram quantity is invalid."))?;
            parsed * [100, 10, 1][digits.len() - 1]
        }
        _ => {
            return Err(AppError::validation(
                "Kilogram quantity must have one to three decimal places.",
            ));
        }
    };
    whole
        .checked_mul(1_000)
        .and_then(|grams| grams.checked_add(grams_fraction))
        .filter(|grams| *grams > 0)
        .ok_or_else(|| AppError::validation("Kilogram quantity is outside the supported range."))
}

pub fn nuts_inventory_cost_milli(price_dzd_per_kg: i64, grams: i64) -> Result<i64, AppError> {
    if price_dzd_per_kg < 0 || grams <= 0 {
        return Err(AppError::validation("Nuts cost inputs are invalid."));
    }
    price_dzd_per_kg
        .checked_mul(grams)
        .ok_or_else(|| AppError::validation("Nuts inventory cost is outside the supported range."))
}

pub fn nuts_line_total_dzd(price_dzd_per_kg: i64, grams: i64) -> Result<i64, AppError> {
    if price_dzd_per_kg < 0 || grams <= 0 {
        return Err(AppError::validation("Nuts line total inputs are invalid."));
    }
    let milli = i128::from(price_dzd_per_kg) * i128::from(grams);
    i64::try_from(round_half_up_i128(milli, 1_000)?)
        .map_err(|_| AppError::validation("Nuts line total is outside the supported range."))
}

pub fn rounding_adjustment_milli(
    payable_dzd: i64,
    inventory_cost_milli_dzd: i64,
) -> Result<i64, AppError> {
    payable_dzd
        .checked_mul(MILLI_DZD_PER_DZD)
        .and_then(|value| value.checked_sub(inventory_cost_milli_dzd))
        .ok_or_else(|| {
            AppError::validation("Purchase rounding adjustment is outside the supported range.")
        })
}

pub fn allocate_inventory_cost_milli(
    inventory_cost_milli_dzd: i64,
    stock_grams: i64,
    sold_grams: i64,
) -> Result<i64, AppError> {
    if inventory_cost_milli_dzd < 0
        || stock_grams <= 0
        || sold_grams <= 0
        || sold_grams > stock_grams
    {
        return Err(AppError::validation(
            "Inventory cost allocation inputs are invalid.",
        ));
    }
    let numerator = i128::from(inventory_cost_milli_dzd) * i128::from(sold_grams);
    i64::try_from(round_half_up_i128(numerator, i128::from(stock_grams))?).map_err(|_| {
        AppError::validation("Allocated inventory cost is outside the supported range.")
    })
}

pub fn flexy_margin(
    face_value_dzd: i64,
    mode: &str,
    configured_value: i64,
) -> Result<i64, AppError> {
    if face_value_dzd <= 0 || configured_value < 0 {
        return Err(AppError::validation("Flexy margin inputs are invalid."));
    }
    match mode {
        "fixed" => Ok(configured_value),
        "percentage" => {
            // configured_value is basis points: 100 bp = 1 percent.
            let numerator = i128::from(face_value_dzd) * i128::from(configured_value);
            i64::try_from(round_half_up_i128(numerator, i128::from(BPS_PER_WHOLE))?)
                .map_err(|_| AppError::validation("Flexy margin is outside the supported range."))
        }
        _ => Err(AppError::validation("Flexy margin mode is invalid.")),
    }
}

fn round_half_up_i128(numerator: i128, denominator: i128) -> Result<i128, AppError> {
    if numerator < 0 || denominator <= 0 {
        return Err(AppError::validation("Rounding inputs are invalid."));
    }
    let quotient = numerator / denominator;
    let remainder = numerator % denominator;
    Ok(if remainder >= (denominator / 2 + denominator % 2) {
        quotient + 1
    } else {
        quotient
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversions_use_configured_values_and_checked_arithmetic() {
        assert_eq!(tobacco_carton_cigarettes(3, 10, 20).unwrap(), 600);
        assert_eq!(tobacco_sale_cigarettes(2, 20).unwrap(), 40);
        assert_eq!(tobacco_sale_cigarettes(1, 5).unwrap(), 5);
        assert!(tobacco_carton_cigarettes(i64::MAX, 2, 20).is_err());
        assert_eq!(nuts_grams(3, "kilogram").unwrap(), 3_000);
        assert_eq!(nuts_grams(250, "gram").unwrap(), 250);
        assert_eq!(parse_nuts_kilograms_to_grams("1.025").unwrap(), 1_025);
        assert_eq!(parse_nuts_kilograms_to_grams("0.005").unwrap(), 5);
        assert!(parse_nuts_kilograms_to_grams("1.0001").is_err());
    }

    #[test]
    fn nuts_cost_precision_rounding_and_reconciliation_are_exact_at_milli_dzd() {
        let inventory = nuts_inventory_cost_milli(1_200, 3_000).unwrap();
        assert_eq!(inventory, 3_600_000);
        assert_eq!(nuts_line_total_dzd(1_200, 3_000).unwrap(), 3_600);
        assert_eq!(rounding_adjustment_milli(3_600, inventory).unwrap(), 0);
        assert_eq!(nuts_inventory_cost_milli(1, 1).unwrap(), 1);
        assert_eq!(nuts_line_total_dzd(1, 1).unwrap(), 0);
        assert_eq!(rounding_adjustment_milli(0, 1).unwrap(), -1);
        let total_cost = 4_500_000;
        let sold_cost = allocate_inventory_cost_milli(total_cost, 4_000, 250).unwrap();
        assert_eq!(sold_cost, 281_250);
        assert_eq!(total_cost - sold_cost, 4_218_750);
        assert_eq!(sold_cost + (total_cost - sold_cost), total_cost);
        assert_eq!(allocate_inventory_cost_milli(123, 5, 5).unwrap(), 123);
        assert!(allocate_inventory_cost_milli(1, 2, 3).is_err());
    }

    #[test]
    fn flexy_margin_is_fixed_or_percentage_with_half_up_rounding() {
        assert_eq!(flexy_margin(1_000, "fixed", 20).unwrap(), 20);
        assert_eq!(flexy_margin(1_000, "percentage", 250).unwrap(), 25);
        assert_eq!(flexy_margin(1, "percentage", 5_000).unwrap(), 1);
        assert_eq!(flexy_margin(1, "percentage", 4_999).unwrap(), 0);
        assert!(flexy_margin(1, "unknown", 10).is_err());
    }
}
