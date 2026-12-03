ALTER TABLE debts RENAME COLUMN start_date TO first_payment;
ALTER TABLE subscriptions RENAME COLUMN start_date TO payment_anchor;
