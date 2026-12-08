# Changelog

## 26.12.19

- Deleting an amortization now happens in one go: the history entry goes, the
  debt gets its amount back and the one-off payment it created goes with it.
  Two deletions racing for the same record can no longer both succeed and pay
  the debt back twice; the second one answers *Payment not found*. Deleting the
  one-off payment still clears its amortization in the same way, and an
  amortization with no linked expense deletes exactly the same.

## 26.12.18

- Clicking outside a select closes the list and leaves the editor open, the
  value unchanged; it works the same on every select, every account/category
  picker and the date picker, on a phone and on a desktop. Before, the click
  reached the field's label, which re-opened the list, and a click past the
  editor closed the whole dialog instead of the list.
- Calendar day rows show the grid card's type badge next to the account, with
  the frequency as text; every row edits and deletes its own record.
- The create button's menu reads **Amortization**, Debt, One-off payment, Budget,
  Subscription from the top.
- **Amortization is a kind of money you can add and edit.** Its editor asks for
  the debt (a select of the debts that still owe something), the amount, the
  date and a note, and previews the remaining balance before saving. Editing a
  payment moves only the difference. Any other record — a plan, a one-off or a
  debt — can be turned into an amortization without duplicating it.
- Amount fields read a comma or a dot: `9,99`, `9.99`, `1.234,56` and
  `1,234.56` all work, with or without spaces or a currency symbol, in the
  editor, the debt amortization and the annual billing amount.
- Debt payments are called **amortizations**: the Money sub-filter, the row
  badge, the card action (`Amortize`), the dashboard and the reports use that
  word.
- The dashboard's upcoming list says what it shows: the next payments while
  collapsed, and every payment this month once expanded.
- Money's bulk bar has one **Select all** that turns into **Clear** when
  everything is selected.
- The grid/list choice is a preference again: it survives reloads and reaches
  other devices the way the theme does.
- The month picker's shortcut reads **Today**.
- Calendar day rows are all editable and deletable, with their real kind.

## 26.12.17

- Remove the pages the router redirects away from: the old Subscriptions,
  Transactions and Debts screens and their cards, forms, dialogs, skeletons and
  tests (about 11 700 lines), plus the notification list state and API, the
  account/category form helpers, a bar chart and a handful of helpers nothing
  referenced. Routes keep redirecting to Money, so nothing a reader can reach
  changes.
- One `ConfirmDialog` answers every confirmation (Calendar delete, the bulk
  delete on Money and the admin user delete, which now puts its buttons in the
  footer), and one `StatCard` renders the four report tiles.
- Less work per render: the Money page builds its debt deck from five fields
  instead of cloning whole rows twice, lowers the needle once per filter pass,
  and the Dashboard resolves each upcoming row's account from one lookup instead
  of cloning the account list per row.
- Reports trades Subscriptions, One-time and Avg / Month for **vs Last Month**,
  **Per Day** and **Top Category**: the change against the previous month with
  its percentage, the month's total split over its days, and the category with
  the largest share. The PDF and the print view carry the same three under Total
  Spending, and Total Spending is still the number they lead with.
- The Dashboard's hero says **Total spending**, not *To transfer*, and reads
  "What this month costs, and what is still left to pay."
- Dialog actions stack the primary button above Cancel on a phone: the shared
  `Dialog` footer owns the layout, and every caller drops its own row.
- Editing a money item can change its kind. A subscription becomes a budget in
  place; saving it as a one-off or a debt writes the new record first and then
  removes the old one. Switching no longer wipes what is already typed.
- Backup download works again: the export query returns the `kind` of each plan,
  each payment's `one_off_payment_id` and a debt's `recurrence`, and a restore
  writes all three back instead of rejecting the file.
- The demo account is named **John Doe**.
- One editor for accounts and categories: the dashboard, Settings ▸ Accounts &
  categories and the inline `Create "…"` of a picker all open the same dialog.
  It is full screen on a phone and a 512 px card on a wide screen, and its Name
  and Icon labels point at their fields instead of leaving orphan `<label>`s.
- A complete demo: four accounts and eight categories, each with its own colour
  and icon; subscriptions on monthly, weekly and yearly schedules with charges
  spread across the month; two budgets, six one-off payments, a manual loan with
  recorded payments and two automatic debts. Every plan and payment carries a
  real logo, and logging into the demo reseeds all of it.
- Remove the Native Shell port: its `nsh/` crate, the `nsh-android` dev shell and
  its Linux dependencies, the migration notes and the reference captures are
  gone. The workspace is backend, frontend and tools again, and the docs describe
  the Dioxus app as the only interface.

## 26.12.16

- Android Back asks the native WebView itself: Android 13+ registers the
  callback the manifest now enables, overlays close first, Settings returns to
  the screen it came from, and leaving asks for a second press within three
  seconds. A page that cannot answer no longer traps the press.
- Money shows the next charge when it differs from the usual amount, keeps the
  recurring `Payment 1/3` counter, and uses the first scheduled date from today
  when no first payment is set. Annual dates accept an optional amount again.
- Every Money card is 288 px tall; the list draws borderless 84 px rows with the
  debt progress inside them. Phones keep one scrollable filter strip, reveal
  Payments under Debts by scrolling to the end, and no longer hide the other
  filters while a debt filter is active.
- Reports centres Spending Trends on the selected month with four months each
  side and a vertical marker, reloads when the period changes, keeps the
  previous report on screen instead of flashing the skeleton, and blurs every
  amount with Hide amounts. The PDF prints Total Spending, Category Breakdown,
  By Account and the trend chart on its first page, By Type on the next, and All
  Charges from its own page, never splitting a section.
- Calendar's month navigation is 256 px and right-aligned on wide screens, fills
  the phone width without an outer frame, and its day dialog adds a payment on
  that date. Dashboard account and category cards close on an outside click.
- Opening an account or category editor no longer builds 922 icons inside the
  click, and the debt payment count unfolds the deck like the card does.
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
