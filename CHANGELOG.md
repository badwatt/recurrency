# Changelog

## 26.12.15

- Android 13+ registers an `OnBackInvokedCallback`, with `onBackPressed` as the
  fallback, so the page is always asked: overlays close, Settings returns to the
  previous screen, and leaving asks for a second press within three seconds. If
  the page cannot answer, the app closes instead of swallowing the press.
- Keep the Payments pill reachable on phones: selecting Debts narrows the row to
  the clear X, Debts and Payments, with Payments tucked beneath a complete Debts
  pill.
## 26.12.14

- Fix Android back: opt out of predictive back so the page receives the press,
  close dialogs, pickers, search and menus first, return from Settings to the
  previous screen, and ask for a second press before leaving.
- Count automatic debt instalments in the Dashboard's To transfer and Pending;
  a manual debt adds only its recorded payments.
- Attach the Payments pill to Debts and list Reports' four money types, with All
  Charges under Category Breakdown.

## 26.12.13

- Make every payment pausable, including one-off payments, with a Paused badge,
  a confirmation and error when a server cannot store it.
- Add a **Paid** badge and a faded card for one-off payments already paid in the
  month they still count for.
- Make the first payment optional and inferred from the billing schedule, and
  never list a charge before it.
- Turn debt payments into their own **Payments** pill attached to Debts, with the
  month's payments unfolding as a deck under the debt card. Both manual and
  automatic debt amortisations become a linked expense in the current month.
- Ask for the payment date (today by default) and offer **Add payment** from the
  payment history.
- Show the whole month in Dashboard's Upcoming Payments, with budgets, debts and
  a Paid state; make Pending follow the same charges and keep To transfer free of
  debt plans.
- Add a complete Reports view: accounts, four fixed types (Budget and Debt
  included), every category even at zero, and an All Charges table.
- Use Inter everywhere, a simple progress bar with only the paid percentage, and
  scroll fades with arrows on horizontal strips. Search looks through active and
  inactive items, Escape clears it, and Android Back closes it.
- Add a searchable icon picker with 900+ icons and a small create dialog for
  accounts and categories.
- Fix the first-paint border flash, keep the app visible without waiting for
  fonts, and close the Add payment menu on an outside click.
- Use the app signing key for notifications instead of requiring JWT_SECRET in
  the environment.

## 26.12.12

- Match NSH’s Money sorting and show one-off payments as inactive after their accounting month.
- Keep Money in grid view on mobile, with the floating button as the only creation control.
- Make Calendar and Reports month navigation fill the available width on mobile.
- Make Android Back dismiss open dialogs, return from Settings to the previous screen, and require a second press within three seconds to exit elsewhere.

## 26.12.11

- Restore the NSH-style mobile search bar and fix the floating create menu.
- Allow debts to be paused and reactivated. Successful bulk status changes clear the affected items from the selection.
- Use **First payment** for debt dates.
- Frontend tests now drive the real handlers (bulk pause/reactivate, the create
  menu, the editor and the debt form), which brings line coverage back above the
  76 % gate.
- Isolate persistence test cleanup so it cannot delete other tests’ temporary files.
