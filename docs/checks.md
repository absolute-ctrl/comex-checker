# Checks

The rules `comex-check` applies. There is no tolerance: a difference of one pair or 0.001 kg is a
finding.

- **Critical** can stop the shipment at customs, at the importer or at the bank.
- **Advisory** should be corrected but would not normally stop it.

Any finding, of either severity, makes the exit code `1`.

A field that a document doesn't carry is never guessed. The comparison is skipped, and the report
lists it under "Not compared".

## Between documents

NF-e paths are relative to `infNFe`. The name in the first column is the `check` value in the JSON
output.

| Check | NF-e | Invoice | Packing List | Severity |
| --- | --- | --- | --- | --- |
| `exporter_name` | `emit/xNome` | `exporter.name` | `exporter_name` column, if present | Critical; Advisory if only case or spacing differs |
| `exporter_cnpj` | `emit/CNPJ` | `exporter.tax_id` | `exporter_tax_id` column, if present | Critical |
| `importer_name` | `dest/xNome` | `buyer.name` | — | Critical |
| `importer_country` | `dest/enderDest/xPais` | `buyer.country` | — | Critical |
| `ncm_list` | `det/prod/NCM` | `lines[].ncm` | `ncm` | Critical |
| `ncm_quantity` | sum of `det/prod/qCom` per NCM | sum of `lines[].quantity` per NCM | sum of `pairs` per NCM | Critical |
| `unit` | `det/prod/uCom` per NCM | `lines[].unit` per NCM | — | Critical |
| `net_weight` | sum of `transp/vol/pesoL` | `totals.net_kg` | sum of `net_kg` | Critical; Advisory if equal once rounded to whole kg |
| `gross_weight` | sum of `transp/vol/pesoB` | `totals.gross_kg` | sum of `gross_kg` | Critical; Advisory if equal once rounded to whole kg |
| `packages` | sum of `transp/vol/qVol` | `totals.packages` | number of rows | Critical |
| `port_of_loading` | `exporta/xLocExporta` | `port_of_loading` | — | Advisory |

Details:

- **CNPJ and NCM** are compared without punctuation: `6403.99.90` equals `64039990`.
- **Country:** the NF-e names it in Portuguese and the invoice in English, so `ESTADOS UNIDOS` equals
  `United States`. The pairs are listed in `src/checks/country.rs`. A country outside that list is
  compared as written, which can raise a false alarm but never hides a difference.
- **Quantity** is compared per NCM because the totals can match while the split is wrong.
- **Units** are never converted: `PR` and `UN` differ.
- **Whole kg:** half a kilo rounds up, so 132.500 becomes 133.
- **NCM missing from a document:** reported once, by `ncm_list`. The quantities are still compared
  between the documents that do list it.

## On the invoice alone

All of these are Critical.

| Check | Rule |
| --- | --- |
| `line_total` | Quantity × unit price equals the line total. A product with fractions of a cent may be rounded to the cent, half up. |
| `invoice_total` | The line totals add up to `totals.amount`. Freight and insurance are not part of that sum. |
| `incoterm_costs` | Freight and insurance appear exactly when the incoterm calls for them (table below). An amount of zero counts as absent. |
| `incoterm_missing` | An invoice that charges freight or insurance must state its incoterm. |

| Incoterm | Freight | Insurance |
| --- | --- | --- |
| EXW, FCA, FAS, FOB | no | no |
| CFR, CPT | yes | no |
| CIF, CIP | yes | yes |
| DAP, DPU, DDP | yes | either |
