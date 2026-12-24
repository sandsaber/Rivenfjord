# R&D 4.3 · Decision protocol v1

The primary workload is a pair of 64³ castle traces on Galaxy A16.
Mac and S26 Ultra repeat the same test. Fit device-local coefficients
only on synthetic 16³, 32³ and 48³ grids. Keep the 64³ traces and
the large bridge out of training. Report a separate transfer diagnostic
on S26 using only Mac coefficients. Limit calibration to 256 samples
and stop accepting training pairs after 500 ms of solver work. If the
fit fails, retain the full path.

Compare full and local execution with the basic model on identical
ordered edits. All six orders run twice across two processes with fresh
state for each arm. Use a fixed shuffle. Also run the extended model
and replay a hindsight schedule chosen by dynamic programming. Use
the measured full/local kernel times at each step and the training
medians for both transition directions. Every replay starts full.
No switch during a quiet tick. Record the offline replay time separately
from its predicted cost.

The primary endpoint sums synchronous update time over the two
traces, including validation, journal writes, decision, conversion
and both consumers. Exclude generation of input commands, reference
audits, drawing, camera motion and recording. Report calibration
separately and estimate how many replays repay it. Both the face
mask array and the occupancy columns must match the dense reference
after every event, including finish-only changes, seams, stale input
and the quiet/wake sequence. Check that the two policies cannot
distinguish identical prefixes before the edit streams diverge.

Screen for rollout only if the basic policy beats **both** fixed
policies by at least 5% median paired time, wins at least 10 of 12
groups against each and regresses neither p95 by more than 5%.
Report all results, including unsuccessful predictions and the
extended feature cost. These are engineering thresholds. They do
not establish end-to-end rendering or multiplayer improvement.

Following the initial Mac screen, also measure an exploratory set of
11 publications through draw submission in the same arm order, outside
the primary interval. Exclude capture and validation. Mac forces a draw
to handle occluded windows. Android waits for the post-draw signal.
Neither endpoint waits for a GPU completion fence.
