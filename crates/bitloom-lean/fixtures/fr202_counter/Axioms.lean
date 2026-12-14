import Proofs

/-!
`#print axioms` evidence surface for FR202 M0.

Building this module prints the axiom dependencies of every delivered theorem;
`scripts/lean-check.sh` captures the output and refuses `sorryAx`.
-/

#print axioms Fr202Counter.reset_clears
#print axioms Fr202Counter.step_increments
#print axioms Fr202Counter.ovf_predicts_wrap
#print axioms Fr202Counter.run_matches_spec
