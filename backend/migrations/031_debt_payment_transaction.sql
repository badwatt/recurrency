-- A payment recorded from a debt becomes a one-off payment, and the two stay
-- linked: deleting either side removes the other.
ALTER TABLE debt_payments
    ADD COLUMN IF NOT EXISTS transaction_id UUID REFERENCES transactions(id) ON DELETE SET NULL;

CREATE INDEX IF NOT EXISTS idx_debt_payments_transaction_id ON debt_payments(transaction_id);
