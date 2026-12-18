use crate::error::AppError;

pub fn average_cost_after_increase(
    current_quantity: i64,
    current_average_cost: i64,
    added_quantity: i64,
    added_unit_cost: i64,
) -> Result<i64, AppError> {
    if current_quantity < 0
        || current_average_cost < 0
        || added_quantity <= 0
        || added_unit_cost < 0
    {
        return Err(AppError::validation(
            "Weighted-average cost inputs are invalid.",
        ));
    }
    if current_quantity == 0 {
        return Ok(added_unit_cost);
    }
    let current_value = current_quantity
        .checked_mul(current_average_cost)
        .ok_or_else(|| AppError::validation("Inventory value is outside the supported range."))?;
    let added_value = added_quantity
        .checked_mul(added_unit_cost)
        .ok_or_else(|| AppError::validation("Purchase value is outside the supported range."))?;
    let total_value = current_value
        .checked_add(added_value)
        .ok_or_else(|| AppError::validation("Inventory value is outside the supported range."))?;
    let total_quantity = current_quantity
        .checked_add(added_quantity)
        .ok_or_else(|| AppError::validation("Stock quantity is outside the supported range."))?;
    Ok(round_half_up(total_value, total_quantity))
}

pub fn average_cost_after_removal(
    current_quantity: i64,
    current_average_cost: i64,
    removed_quantity: i64,
    removed_unit_cost: i64,
) -> Result<i64, AppError> {
    if current_quantity < 0
        || current_average_cost < 0
        || removed_quantity <= 0
        || removed_quantity > current_quantity
        || removed_unit_cost < 0
    {
        return Err(AppError::validation(
            "Inventory cost reversal inputs are invalid.",
        ));
    }
    let remaining_quantity = current_quantity - removed_quantity;
    if remaining_quantity == 0 {
        return Ok(current_average_cost);
    }
    let current_value = current_quantity
        .checked_mul(current_average_cost)
        .ok_or_else(|| AppError::validation("Inventory value is outside the supported range."))?;
    let removed_value = removed_quantity
        .checked_mul(removed_unit_cost)
        .ok_or_else(|| {
            AppError::validation("Reversed inventory value is outside the supported range.")
        })?;
    let remaining_value = current_value.checked_sub(removed_value).ok_or_else(|| {
        AppError::validation("The purchase cost reversal exceeds the remaining inventory value.")
    })?;
    if remaining_value < 0 {
        return Err(AppError::validation(
            "The purchase cost reversal exceeds the remaining inventory value.",
        ));
    }
    Ok(round_half_up(remaining_value, remaining_quantity))
}

fn round_half_up(value: i64, divisor: i64) -> i64 {
    let quotient = value / divisor;
    let remainder = value % divisor;
    let round_threshold = divisor / 2 + divisor % 2;
    if remainder >= round_threshold {
        quotient + 1
    } else {
        quotient
    }
}

#[cfg(test)]
mod tests {
    use super::{average_cost_after_increase, average_cost_after_removal};

    #[test]
    fn weighted_average_uses_round_half_up_and_resets_when_empty() {
        assert_eq!(average_cost_after_increase(2, 100, 1, 101).unwrap(), 100);
        assert_eq!(average_cost_after_increase(1, 100, 1, 101).unwrap(), 101);
        assert_eq!(average_cost_after_increase(0, 999, 4, 130).unwrap(), 130);
    }

    #[test]
    fn removal_reverses_inventory_value_without_negative_cost() {
        assert_eq!(average_cost_after_removal(5, 150, 2, 100).unwrap(), 183);
        assert_eq!(average_cost_after_removal(2, 150, 2, 100).unwrap(), 150);
        assert!(average_cost_after_removal(3, 100, 2, 200).is_err());
    }
}
