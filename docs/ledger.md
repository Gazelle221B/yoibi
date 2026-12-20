# Voyage ledger

Each unload creates a signed record of the cargo and base points observed by the local game. A crew member signs only after observing the same unload locally, with a tick difference of at most 20. All crew members must also agree on the night totals when those fields are present.

The current record carries two additional integer fields. `nightLamps` is the number of lamps delivered during the current night after this unload, capped at 20 by the simulation. `nightScore` is the accumulated additional score for that night after this unload, including watch and storm bonuses. It is separate from the current unload's `points`. Both fields are included in the canonical record that each crew member signs. The identifier starts with `yoibi/v2/`.

The journal derives the current watch from the lamp total. Four lamps advance the watch, up to the fifth watch. Twenty lamps display dawn. A dawn record remains in the ledger when the next chart starts. Ledger entries retain the totals at the time of their unload, even if a later sinking reduces the simulation's night progress.

Earlier records omit both night fields and retain their `yoibi/v1/` identifiers and original signed bytes. Opening, merging or importing them never inserts default values. The encrypted backup envelope and detached signature filename remain version 1 because both can already carry the full canonical record. A proposal with missing, out-of-range or mismatched night fields is not countersigned. A newer local observation does not countersign an older proposal that omits the fields.

The ledger records agreement about locally observed state. It does not establish an independent authority over the captain's simulation.

The caller invokes `retry(performance.now())` on the current manifest instance. Retries run at most once per second for each of the eight retained voyages, for at most 24 rounds and only within the existing 30-second freshness window. An unsigned original seat receives the original offer. A seat that has signed receives the latest proof set until it acknowledges that exact set using packet kind 13. A late acknowledgement cannot confirm a newer set. Once acknowledged, a voyage sends no further traffic unless another crew signature arrives.

Repeated offers reuse the guest's saved signature for the identical record. They never create a second entry or replace its witnessed observation. Repeated updates acknowledge the guest's current verified proof set without another vault write. The original transport ID, DID and seat must still match before any retry is sent. Departed or replaced seats receive nothing. `close()` clears retained state and disables queued work. There is no internal timer.