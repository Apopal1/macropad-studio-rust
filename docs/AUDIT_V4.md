# V4 · Review follow-up

Numbers follow the V3 audit. This describes the changes in the alpha and the scope of the evidence. Acceptance on physical devices is tracked separately.

| ID | Change | Evidence or open check |
|---|---|---|
| 01 | Restore selection by ID, fall back on missing draft. | Undo after add/duplicate; visit all pages. |
| 02 | One compact serializer and 2 MiB limit before replacement. | Round trip near the limit, reject oversize, preserve previous files. |
| 03 | Connected HA address and draft are distinct. | Late status UI test and separate mock session tests. |
| 04 | Modal deletion binds target ID and rechecks eligibility. | Selection and active-mode test. |
| 05 | Active changes no longer overwrite imported foreign IDs. | Imported draft test. |
| 06 | Guard native dialogs; check original step snapshot before applying a result. | Stale application picker test. Conflicts discard the old result, not the new edit. |
| 07 | Preview slot swaps for library profiles 9–12 and guard active mode. | Editor tests; verify final mappings on pad. |
| 08 | Retain accepted replies under backpressure. Deliver nine artwork clips together. | Saturated queue and invalid bank tests. |
| 09 | Macro waits for controller result and checks cancellation. | Failed mode and pending pause tests. Controller success is not a USB acknowledgement. |
| 10 | Test deadline from submission, caller-side cancel, step timeline. | Late execution, full queue, pause and simulation tests. |
| 11 | Compare mode, mask and label. Block newly remapped banks until readback. | Readback and capture-time gate tests; device pending. |
| 12 | Validate and persist candidate HA connection before publication. | Failed commit preserves old mock session. |
| 13 | Bind jobs to session ID and reject HA input captured during transition. | Local mock servers and queued press tests. |
| 14 | Release only outstanding injected inputs in reverse order. | Prefix cleanup test; actual SendInput pending. |
| 15 | Sanitize import failures before recording them. | Malformed artwork test and import review. |
| 16 | Separate profile and OLED saves, upload only saved clips, reject stale replies. | Save scope, late edits and old confirmation tests. |
| 17 | Select profile, key, entity, service and append/replace explicitly. | Guided HA test; real installation pending. |
| 18 | Scale nine keys to available space; truncate with tooltips. | Visible key order at three viewport sizes and pointer tests. |
| 19 | Named automatic option, checked color and focus indicator. | Inspector render; keyboard and assistive tech pending. |
| 20 | Schedule frames by individual durations. | Mixed-duration test; timing on device pending. |
| 21 | Index and filter catalog, render visible rows. | Code inspection; large live catalog performance pending. |
| 22 | Activity search, error filter and readable Windows conflicts. | Widget review; deliberate conflict test on Windows pending. |
| 23 | Isolated demo storage, including explicit data roots. | Demo isolation test. |

See [automated results](VERIFICATION.md) and [Windows acceptance](WINDOWS_ACCEPTANCE.md).
