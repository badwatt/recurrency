-- The backend calls a one-off payment what it is; the table follows.
ALTER TABLE transactions RENAME TO one_off_payments;

ALTER INDEX IF EXISTS idx_transactions_user_id RENAME TO idx_one_off_payments_user_id;
ALTER INDEX IF EXISTS idx_transactions_date RENAME TO idx_one_off_payments_date;
ALTER INDEX IF EXISTS idx_transactions_account_id RENAME TO idx_one_off_payments_account_id;
ALTER INDEX IF EXISTS idx_transactions_user_date RENAME TO idx_one_off_payments_user_date;

ALTER TABLE debt_payments RENAME COLUMN transaction_id TO one_off_payment_id;
ALTER INDEX IF EXISTS idx_debt_payments_transaction_id
    RENAME TO idx_debt_payments_one_off_payment_id;
