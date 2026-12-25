# Verification

## 1. Only exact collision reports permit a new attempt [critical]

- [x] 1.1 @regression (agent) Reproduce the Ubuntu address-qualified diagnostic on the owned supervisor path -> The local controlled child printed the exact address-qualified report from Ubuntu job 159334129270. The new regression failed on the prior code with one attempt where three were expected, then passed with three. The unrelated exit still stops after one.
- [x] 1.2 @unit (agent) Compare the two complete reports to altered hosts, port numbers and surrounding text -> The exact bare and address-qualified lines passed, including CRLF. Altered ports, hosts, punctuation, prefixes and suffixes were all rejected.
- [x] 1.3 @integration (agent) Use the bundled engine against one and repeated occupied loopback ports -> Ten managed-memory startup tests passed on macOS, including a real bundled Dolt retry with a held listener, three occupied ports, a foreign authenticated instance, timeout and parent cancellation.
