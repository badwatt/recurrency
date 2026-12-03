# Changelog

## 26.12.11

- Restore the NSH-style mobile search bar and fix the floating create menu.
- Allow debts to be paused and reactivated. Successful bulk status changes clear the affected items from the selection.
- Use **First payment** for debt dates.
- Frontend tests now drive the real handlers (bulk pause/reactivate, the create
  menu, the editor and the debt form), which brings line coverage back above the
  76 % gate.
- Isolate persistence test cleanup so it cannot delete other tests’ temporary files.
