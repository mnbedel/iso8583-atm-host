use super::pad_or_trim_ascii;

/// Standard ISO 8583 transaction types represented by digits 1-2 of Processing Code (DE 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransactionType {
    Purchase,              // 00 - Goods and services / purchase
    CashWithdrawal,        // 01 - Cash withdrawal / cash advance
    PurchaseWithCashback,  // 09 - Purchase with cashback
    Refund,                // 20 - Return / refund
    Deposit,               // 21 - Cash / check deposit
    AvailableFundsInquiry, // 30 - Available funds inquiry
    BalanceInquiry,        // 31 - Balance inquiry
    MiniStatement,         // 38 - Mini statement request
    FundsTransfer,         // 40 - Cardholder account-to-account transfer
    Payment,               // 50 - Bill / utility / loan payment
    PinChange,             // 90 - PIN change
    PinUnblock,            // 91 - PIN unblock
    Unknown(u8),
}

impl TransactionType {
    pub fn from_code(code: &str) -> Self {
        match code {
            "00" => Self::Purchase,
            "01" => Self::CashWithdrawal,
            "09" => Self::PurchaseWithCashback,
            "20" => Self::Refund,
            "21" => Self::Deposit,
            "30" => Self::AvailableFundsInquiry,
            "31" => Self::BalanceInquiry,
            "38" => Self::MiniStatement,
            "40" => Self::FundsTransfer,
            "50" => Self::Payment,
            "90" => Self::PinChange,
            "91" => Self::PinUnblock,
            other => Self::Unknown(other.parse().unwrap_or(99)),
        }
    }

    pub fn requires_amount(&self) -> bool {
        matches!(
            self,
            Self::Purchase
                | Self::CashWithdrawal
                | Self::PurchaseWithCashback
                | Self::Refund
                | Self::Deposit
                | Self::FundsTransfer
                | Self::Payment
        )
    }
}

/// Standard ISO 8583 account types represented by digits 3-4 (From) and 5-6 (To) of DE 3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountType {
    Unspecified,    // 00
    Savings,        // 10
    Checking,       // 20
    CreditFacility, // 30
    Universal,      // 40
    Unknown,
}

impl AccountType {
    pub fn from_code(code: &str) -> Self {
        match code {
            "00" => Self::Unspecified,
            "10" => Self::Savings,
            "20" => Self::Checking,
            "30" => Self::CreditFacility,
            "40" => Self::Universal,
            _ => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessingCode {
    pub tx_type: TransactionType,
    pub from_account: AccountType,
    pub to_account: AccountType,
    pub raw: String,
}

impl ProcessingCode {
    pub fn parse(raw: &str) -> Self {
        let padded = pad_or_trim_ascii(raw, 6, '0');
        Self {
            tx_type: TransactionType::from_code(&padded[0..2]),
            from_account: AccountType::from_code(&padded[2..4]),
            to_account: AccountType::from_code(&padded[4..6]),
            raw: padded,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_withdrawal_from_savings_to_unspecified() {
        let pc = ProcessingCode::parse("011000");
        assert_eq!(pc.tx_type, TransactionType::CashWithdrawal);
        assert_eq!(pc.from_account, AccountType::Savings);
        assert_eq!(pc.to_account, AccountType::Unspecified);
        assert_eq!(pc.raw, "011000");
        assert!(pc.tx_type.requires_amount());
    }

    #[test]
    fn parses_funds_transfer_and_inquiry_amount_requirements() {
        let transfer = ProcessingCode::parse("401020");
        assert_eq!(transfer.tx_type, TransactionType::FundsTransfer);
        assert_eq!(transfer.from_account, AccountType::Savings);
        assert_eq!(transfer.to_account, AccountType::Checking);
        assert!(transfer.tx_type.requires_amount());

        let inquiry = ProcessingCode::parse("312000");
        assert_eq!(inquiry.tx_type, TransactionType::BalanceInquiry);
        assert_eq!(inquiry.from_account, AccountType::Checking);
        assert!(!inquiry.tx_type.requires_amount());

        let pin_change = ProcessingCode::parse("901000");
        assert_eq!(pin_change.tx_type, TransactionType::PinChange);
        assert!(!pin_change.tx_type.requires_amount());
    }

    #[test]
    fn pads_short_code_and_handles_unknown_types() {
        let short = ProcessingCode::parse("1000");
        assert_eq!(short.raw, "001000");
        assert_eq!(short.tx_type, TransactionType::Purchase);
        assert_eq!(short.from_account, AccountType::Savings);

        let unknown = ProcessingCode::parse("994030");
        assert_eq!(unknown.tx_type, TransactionType::Unknown(99));
        assert_eq!(unknown.from_account, AccountType::Universal);
        assert_eq!(unknown.to_account, AccountType::CreditFacility);
    }
}
