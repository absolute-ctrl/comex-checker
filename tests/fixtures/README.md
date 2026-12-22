# Test fixtures

**Every file here is fictional.** The companies, the CNPJ and the values are made up. No file started
from a real document. The CNPJ is the all-nines number with check digits computed by `src/cnpj.rs`.

Each folder is one shipment: `nfe.xml`, `invoice.json` and `packing.csv`. Outside `ok/`, only the
invoice changes.

| Folder | Planted mistake | Expected findings |
| --- | --- | --- |
| `ok/` | none | none |
| `ncm_split/` | 12 pairs moved from one NCM to the other; the total is still 180 | 2 Critical: `ncm_quantity` for each NCM |
| `weight_rounding/` | invoice weights rounded to whole kg | 2 Advisory: `net_weight`, `gross_weight` |
| `freight_on_fob/` | a freight line on an FOB invoice | 1 Critical: `incoterm_costs` |
