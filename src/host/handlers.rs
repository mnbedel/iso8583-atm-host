use crate::iso::{Iso8583Message, ProcessingCode, TransactionType};

/// Core ATM Host business logic covering standard ISO 8583 financial/ATM transactions.
pub struct AtmHost {
    // Wire core banking ledger, account store, HSM client, and idempotency cache here.
}

impl Default for AtmHost {
    fn default() -> Self {
        Self::new()
    }
}

impl AtmHost {
    pub fn new() -> Self {
        Self {}
    }

    pub async fn handle_message(&self, req: Iso8583Message) -> Iso8583Message {
        let proc_display = req.get_field(3).unwrap_or("-");
        println!(
            "[REQ] MTI={} PROC={} STAN={} TERM={}",
            req.mti,
            proc_display,
            req.get_field(11).unwrap_or("-"),
            req.get_field(41).unwrap_or("-")
        );

        let mut resp = Iso8583Message::new(req.response_mti());

        // Echo standard correlation and terminal fields
        for &f in &[3u8, 4, 11, 37, 41] {
            if let Some(val) = req.get_field(f) {
                resp.set_field(f, val);
            }
        }

        let response_code = match req.mti.as_str() {
            "0800" => self.process_network_management(&req).await,
            "0100" => self.process_authorization(&req).await,
            "0200" => self.process_financial_request(&req, &mut resp).await,
            "0220" | "0221" => self.process_financial_advice(&req, &mut resp).await,
            "0400" | "0420" | "0421" => self.process_reversal(&req).await,
            _ => "12", // Invalid transaction
        };

        resp.set_field(39, response_code);
        println!(
            "[RSP] MTI={} PROC={} RC={}",
            resp.mti, proc_display, response_code
        );
        resp
    }

    async fn process_network_management(&self, _req: &Iso8583Message) -> &'static str {
        // Sign-on, sign-off, echo test, or working key exchange
        "00"
    }

    async fn process_authorization(&self, req: &Iso8583Message) -> &'static str {
        let Some(proc) = req.processing_code() else {
            return "12";
        };
        match proc.tx_type {
            TransactionType::Purchase
            | TransactionType::CashWithdrawal
            | TransactionType::PurchaseWithCashback => "00",
            _ => "12",
        }
    }

    async fn process_financial_request(
        &self,
        req: &Iso8583Message,
        resp: &mut Iso8583Message,
    ) -> &'static str {
        let Some(proc) = req.processing_code() else {
            return "12";
        };
        let amount_cents: u64 = req.get_field(4).unwrap_or("0").parse().unwrap_or(0);

        if proc.tx_type.requires_amount() && amount_cents == 0 {
            return "13"; // Invalid amount
        }

        match proc.tx_type {
            TransactionType::Purchase => self.handle_purchase(&proc, amount_cents).await,
            TransactionType::CashWithdrawal => {
                self.handle_cash_withdrawal(&proc, amount_cents, resp).await
            }
            TransactionType::PurchaseWithCashback => {
                self.handle_purchase_with_cashback(&proc, amount_cents, resp)
                    .await
            }
            TransactionType::Refund => self.handle_refund(&proc, amount_cents, resp).await,
            TransactionType::Deposit => self.handle_deposit(&proc, amount_cents, resp).await,
            TransactionType::AvailableFundsInquiry => {
                self.handle_available_funds_inquiry(&proc, resp).await
            }
            TransactionType::BalanceInquiry => self.handle_balance_inquiry(&proc, resp).await,
            TransactionType::MiniStatement => self.handle_mini_statement(&proc, resp).await,
            TransactionType::FundsTransfer => {
                self.handle_funds_transfer(&proc, amount_cents, resp).await
            }
            TransactionType::Payment => self.handle_payment(&proc, amount_cents, resp).await,
            TransactionType::PinChange => self.handle_pin_change(&proc, req).await,
            TransactionType::PinUnblock => self.handle_pin_unblock(&proc, req).await,
            TransactionType::Unknown(_) => "12",
        }
    }

    async fn process_financial_advice(
        &self,
        req: &Iso8583Message,
        resp: &mut Iso8583Message,
    ) -> &'static str {
        let Some(proc) = req.processing_code() else {
            return "12";
        };
        let amount_cents: u64 = req.get_field(4).unwrap_or("0").parse().unwrap_or(0);
        match proc.tx_type {
            TransactionType::Purchase
            | TransactionType::CashWithdrawal
            | TransactionType::PurchaseWithCashback
            | TransactionType::Refund
            | TransactionType::Deposit
            | TransactionType::FundsTransfer
            | TransactionType::Payment => {
                let _ = amount_cents;
                resp.set_field(54, "000000000000");
                "00"
            }
            _ => "12",
        }
    }

    async fn process_reversal(&self, _req: &Iso8583Message) -> &'static str {
        // Idempotently reverse prior financial/auth impact via STAN (F11) + RRN (F37) + Term (F41)
        "00"
    }

    async fn handle_purchase(&self, _proc: &ProcessingCode, _amount_cents: u64) -> &'static str {
        "00"
    }

    async fn handle_cash_withdrawal(
        &self,
        _proc: &ProcessingCode,
        _amount_cents: u64,
        resp: &mut Iso8583Message,
    ) -> &'static str {
        resp.set_field(54, "000000000000");
        "00"
    }

    async fn handle_purchase_with_cashback(
        &self,
        _proc: &ProcessingCode,
        _amount_cents: u64,
        resp: &mut Iso8583Message,
    ) -> &'static str {
        resp.set_field(54, "000000000000");
        "00"
    }

    async fn handle_refund(
        &self,
        _proc: &ProcessingCode,
        _amount_cents: u64,
        resp: &mut Iso8583Message,
    ) -> &'static str {
        resp.set_field(54, "000000000000");
        "00"
    }

    async fn handle_deposit(
        &self,
        _proc: &ProcessingCode,
        _amount_cents: u64,
        resp: &mut Iso8583Message,
    ) -> &'static str {
        resp.set_field(54, "000000000000");
        "00"
    }

    async fn handle_available_funds_inquiry(
        &self,
        _proc: &ProcessingCode,
        resp: &mut Iso8583Message,
    ) -> &'static str {
        resp.set_field(54, "000000000000");
        "00"
    }

    async fn handle_balance_inquiry(
        &self,
        _proc: &ProcessingCode,
        resp: &mut Iso8583Message,
    ) -> &'static str {
        resp.set_field(54, "000000000000");
        "00"
    }

    async fn handle_mini_statement(
        &self,
        _proc: &ProcessingCode,
        resp: &mut Iso8583Message,
    ) -> &'static str {
        resp.set_field(54, "000000000000");
        "00"
    }

    async fn handle_funds_transfer(
        &self,
        _proc: &ProcessingCode,
        _amount_cents: u64,
        resp: &mut Iso8583Message,
    ) -> &'static str {
        resp.set_field(54, "000000000000");
        "00"
    }

    async fn handle_payment(
        &self,
        _proc: &ProcessingCode,
        _amount_cents: u64,
        resp: &mut Iso8583Message,
    ) -> &'static str {
        resp.set_field(54, "000000000000");
        "00"
    }

    async fn handle_pin_change(
        &self,
        _proc: &ProcessingCode,
        _req: &Iso8583Message,
    ) -> &'static str {
        "00"
    }

    async fn handle_pin_unblock(
        &self,
        _proc: &ProcessingCode,
        _req: &Iso8583Message,
    ) -> &'static str {
        "00"
    }
}
