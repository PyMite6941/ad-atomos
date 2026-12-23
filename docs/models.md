---
layout: page
title: Simulation models
permalink: /models/
---

All model code is in `src/sim/`, in SI units. Nothing about how things are drawn feeds
back into it. The eight worlds are independent and each has its own clock.

## Microbes

*E. coli*-like cells, in steps of 0.01 s.

- **Swimming:** constant thrust, so speed is inversely proportional to viscosity. The
  default 20 µm/s in water at 25 °C is a typical value; run-and-tumble behaviour follows
  H. C. Berg and D. A. Brown, *Nature* 239 (1972), 500–504,
  [doi:10.1038/239500a0](https://doi.org/10.1038/239500a0).
- **Water viscosity:** 2.414×10⁻⁵ · 10^(247.8 / (T − 140)) Pa·s, T in kelvin.
- **Wobble:** rotational diffusion, kT / 8πηa³, with a = 1.52 µm chosen to give the
  0.062 rad²/s Berg and Brown measured for *E. coli* at 32 °C. Cells also drift by
  translational Brownian motion, kT / 6πηa with a = 1 µm.
- **Tumbling:** random, at the set average rate. Each tumble turns the cell by 68° on
  average (standard deviation 36°), as Berg and Brown measured, so cells partly keep
  their old direction.
- **Chemotaxis:** the tumble rate is multiplied by exp(−sensitivity × change of smell per
  second), kept between 0.2 and 3. *Assumption.*
- **Smell:** receptors respond to ln(1 + c / 0.01 mM) of sugar minus the same for
  repellent (log-sensing, as real receptors do over a wide range). The 0.01 mM is an
  *assumption*.
- **Dissolved chemicals:** glucose (D = 6.7×10⁻¹⁰ m²/s at 25 °C) and a generic
  repellent (10⁻⁹ m²/s) diffuse on a grid of up to 12³ voxels and are carried by the
  current; D scales as T/η (Stokes–Einstein). Crystals hold the concentration you set
  around themselves. Beyond walled edges is fresh liquid at the background level.
- **Eating and growth:** Monod kinetics, μ = μ(T)·S / (K_s + S) with K_s = 0.015 mM;
  yield 0.5 g dry mass per g glucose; a newborn cell weighs 0.28 pg dry. μ(T) follows
  Rosso's cardinal temperature model (5 / 39 / 47 °C, fastest 0.9 per hour, so about
  47 minutes to double at 37 °C). Cells divide at twice their birth mass. All values
  are typical for *E. coli* on glucose and approximate.
- **Heat death:** above 47 °C, D₆₀ = 90 s and z = 5 °C. *Approximate.*
- **Time-lapse:** growth takes tens of minutes, so eating, growth and death run
  "Growth time-lapse" times faster than swimming. Swimming and diffusion are real-time.
- **Contacts:** overlapping cells (1.5 µm) are pushed apart; cells slide along obstacles.
  There is no fluid dynamics.

## Reactions

Gas-phase reactions, one molecule at a time, with Gillespie's stochastic simulation
algorithm (exact for well-mixed mass-action kinetics).

| Reaction | Forward rate constant | Source |
|---|---|---|
| H₂ + I₂ ⇌ 2 HI | 10¹¹ L/(mol·s) · exp(−165 kJ/mol / RT) | fit to Sullivan (1967), approximate |
| N₂O₄ ⇌ 2 NO₂ | 4×10¹⁴ /s · exp(−54.4 kJ/mol / RT) | order of magnitude near 1 bar |
| NO + O₃ ⇌ NO₂ + O₂ | 3.0×10⁻¹² exp(−1500/T) cm³/(molecule·s) | NASA JPL evaluation (2019) |

Reverse rates follow from the equilibrium constant K = exp(−ΔG°/RT), with ΔH° and S°
from the NIST Chemistry WebBook taken as constant with temperature, so the mixture
settles at the equilibrium thermodynamics predicts (tested: K for N₂O₄ ⇌ 2 NO₂ is
0.15 bar at 25 °C; for HI about 54 at 698 K). The box is rigid; its size comes from
the starting pressure. Molecule positions are only a picture: molecules drift slowly
and are drawn 4× larger, and the ones that react are picked near each other. Where
they are never changes how fast they react.

## Neurons

Small networks of spiking neurons, in steps of 0.025 ms. At 1× speed, one second of
watching shows 50 ms.

**Cell types** (Izhikevich's model, v′ = 0.04v² + 5v + 140 − u + I, u′ = a(bv − u),
reset to c and u + d at +30 mV; parameters from E. M. Izhikevich, *IEEE Transactions
on Neural Networks* 14 (2003) 1569–1572 and 15 (2004) 1063–1070):

| Type | Where | a | b | c | d |
|---|---|---|---|---|---|
| Regular spiking | cortex, excitatory pyramidal cells (most common) | 0.02 | 0.2 | −65 | 8 |
| Intrinsically bursting | cortex layer 5 pyramidal cells | 0.02 | 0.2 | −55 | 4 |
| Chattering | cortex layer 2/3 pyramidal cells (fast gamma bursts) | 0.02 | 0.2 | −50 | 2 |
| Fast spiking | cortex, inhibitory basket cells | 0.1 | 0.2 | −65 | 2 |
| Low-threshold spiking | cortex, inhibitory interneurons | 0.02 | 0.25 | −65 | 2 |
| Thalamocortical | thalamus, relay cells | 0.02 | 0.25 | −65 | 0.05 |
| Resonator | brainstem (mesencephalic V) cells | 0.1 | 0.26 | −65 | 2 |

The model reproduces each type's firing *pattern* (tested: regular spiking cells
adapt, fast-spiking cells fire far faster, bursting and chattering cells open with
closely spaced spikes), not its ion channels.

**Squid giant axon** is the full Hodgkin–Huxley model (A. L. Hodgkin and A. F. Huxley,
*J. Physiol.* 117 (1952) 500–544): sodium, potassium and leak currents with the original
rate functions, ḡNa = 120, ḡK = 36, ḡL = 0.3 mS/cm², E = +50, −77, −54.4 mV, 1 µF/cm².
Rates scale by 3 per 10 °C from 6.3 °C. Tested: rests near −65 mV, needs about
6 µA/cm² to fire repeatedly, fires about 70 times a second at 10 µA/cm² and peaks
above +25 mV. It is drawn as a cell body, though the real axon is a 0.5 mm-wide tube.

**Network:** cells are scattered through a cube (a cortical column is about 300 µm
across). Each cell connects to a set number of others, preferring near ones (100 µm
length scale). Spikes arrive after distance ÷ axon speed (0.1–1 m/s for thin
unmyelinated cortical axons; up to 100 m/s for thick myelinated ones), then add a
current decaying in 5 ms (excitatory, AMPA-like) or 10 ms (inhibitory, GABA-A-like).
Real cortical neurons have thousands of synapses; this network has tens, with
stronger synapses to compensate, and random background input (held for 1 ms at a time,
as in Izhikevich 2003) stands in for the rest of the brain. About 20% of cortical
neurons are inhibitory, the default share. Tested: the default cortex fires a few to a
few tens of spikes per second per cell, typical of real cortex. Synapse strengths
and the background input are in the model's own units, not physical currents
(except µA/cm² for the squid axon).

## Axon

An impulse travelling along a nerve fibre, modelled as a cable of membrane
compartments. Each compartment's voltage obeys C dV/dt = −I_ion + current from its
neighbours through the axoplasm (resistivity ρ); voltages are solved implicitly
(backward Euler, tridiagonal solve) in steps of 2 µs, gates by exponential Euler.

- **Bare (unmyelinated) fibres** are Hodgkin–Huxley membrane all along, in
  compartments a twentieth of the resting length constant. Tested: the squid giant
  axon (476 µm, 35.4 Ω·cm, 18.5 °C) conducts at 18.7 m/s; Hodgkin and Huxley (1952)
  computed 18.8 m/s and measured 21.2 m/s. Warming speeds it, a weak stimulus fires
  nothing, and speed grows with the square root of diameter (tested: 4× wider ≈ 2×
  faster), as cable theory predicts.
- **Mammalian bare fibres** (C fibres) use the same kinetics shifted so 37 °C acts
  like the squid at 18.5 °C (*assumption*: squid channels themselves stop working near
  30 °C, while mammalian ones are adapted to body heat). Tested: a 1–4 µm fibre
  conducts at about 0.6–1.2 m/s; real C fibres conduct at 0.5–2 m/s.
- **Myelinated fibres** have nodes of Ranvier 1 µm long every 100 fibre diameters;
  the axon is 0.7 of the fibre's diameter. Between nodes, the myelin is a capacitor
  and leak of one membrane per 8.5 nm of sheath (17 nm per wrap), so thicker fibres
  have thicker sheaths: this is what makes speed proportional to diameter. Nodes use
  Hodgkin–Huxley kinetics (Q10 = 3 from 6.3 °C) at 100× the squid's channel density,
  a simplification *chosen to match measured speeds* (real nodal channels differ).
  Tested: about 4.7 m/s per µm of fibre diameter (47 m/s at 10 µm), against 4.5–6
  measured in mammals (Hursh 1939; Boyd and Kalu 1979); speed doubles when the
  diameter doubles; and it is more than 10× faster than a bare fibre of the same size.

The stimulus is a 0.1 ms current pulse at the near end; its strength is relative
(1 ≈ the weakest that fires). Speed is measured between points a quarter and three
quarters of the way along. The fibre is drawn thicker than life.

## Enzymes

Real enzymes turning substrate into product, one molecule at a time, by Gillespie's
stochastic simulation algorithm:

    E + S ⇌ ES → E + P        E + I ⇌ EI   (optional competitive inhibitor)

| Enzyme | Substrate | k_cat (1/s) | k_cat/K_M (1/(M·s)) | K_M |
|---|---|---|---|---|
| Acetylcholinesterase | acetylcholine | 1.4 × 10⁴ | 1.6 × 10⁸ | 88 µM |
| Carbonic anhydrase | CO₂ | 4 × 10⁵ | 8.3 × 10⁷ | 4.8 mM |
| Fumarase | fumarate | 800 | 1.6 × 10⁸ | 5 µM |
| β-Lactamase | benzylpenicillin | 2000 | 1 × 10⁸ | 20 µM |

k_cat and k_cat/K_M are the textbook values (Lehninger, *Principles of Biochemistry*,
tables of turnover numbers and specificity constants; approximate, near 25 °C); K_M
follows from the two. Binding is taken as nearly diffusion-limited, 10⁹ /(M·s), so
unbinding is k₋₁ = k₁·K_M − k_cat; only K_M and k_cat affect the steady rate. The
inhibitor binds at 10⁸ /(M·s) and leaves at that times K_i.

Michaelis–Menten kinetics, v = k_cat·[E]·[S] / (K_M + [S]), is **not** built in: it
emerges from the single-molecule events. Tested: for all four enzymes the measured
rate matches it within 15%, enzymes at [S] = 2 K_M run at about two-thirds of top
speed, and a competitive inhibitor slows them by the predicted factor
(K_M × (1 + [I]/K_i)). Nothing is created or lost.

Limits: one enzyme box holds at most 4000 small molecules, so the enzyme is more
concentrated than in a cell (to keep at least 200 substrates per enzyme). Positions are
only a picture: molecules drift slowly and are drawn larger than life, and the
nearest one is the one shown binding. Temperature and pH are not modelled.

## DNA

| Form | Rise per pair | Radius | Pairs per turn |
|---|---|---|---|
| A | 0.26 nm | 1.15 nm | 11 |
| B | 0.34 nm | 1.0 nm | 10.5 |
| Z | 0.37 nm | 0.9 nm | 12, left-handed |

Rounded, representative values; see C. R. Calladine et al., *Understanding DNA*, 3rd ed.
(2004). Strands are drawn exactly opposite each other, so there are no major and minor
grooves. Any sequence can take any form, unlike real DNA.

**Melting point:** under 14 pairs, 2 °C per A/T and 4 °C per G/C (Wallace rule).
Otherwise 81.5 + 16.6·log₁₀[Na⁺] + 0.41·(%GC) − 675/N. Both are rough bench estimates.
The 3 °C-wide melting curve, 2-second response and opening from the ends are
*assumptions* for display.

## Atoms

Pairwise 12-6 Lennard-Jones forces, velocity Verlet, 2 fs steps. At 1× speed, one second
shows 1.2 ps.

| Element | σ | ε/k | Mass |
|---|---|---|---|
| Neon | 2.749 Å | 35.6 K | 20.180 u |
| Argon | 3.405 Å | 119.8 K | 39.948 u |
| Krypton | 3.60 Å | 171 K | 83.798 u |
| Xenon | 4.10 Å | 221 K | 131.293 u |

Commonly tabulated values; published fits differ by a few percent. Argon's are in
D. Frenkel and B. Smit, *Understanding Molecular Simulation*, 2nd ed. (2002).

Starting velocities are random, with no overall drift, scaled to the set temperature. The
thermostat is Berendsen's, with a 0.5 ps time constant. There is no cutoff; a wrapping
box uses the nearest copy of each atom. Quantum effects, which matter for neon, are
ignored, as are chemical bonds and charges.

## Brain

The left half of a brain, which feels the right hand and moves it, as 16 areas of
Izhikevich (2003) spiking neurons (40 per area by default, 20% inhibitory; thalamic
cells use the thalamocortical type). Each area has sparse local connections and
background noise; 17 pathways join them, each with its own conduction delay, so a
signal takes real time to climb the hierarchy. Exponential synapses (5 ms excitatory,
10 ms inhibitory), 0.1 ms steps. Simulated seconds run at a quarter speed by default.

**The senses.** A stimulus reaches its first area after its transduction and nerve
delay: light 30 ms to the retina's output (phototransduction is slow); sound 2 ms (hair
cells); touch 15 ms (0.8 m of Aβ fibre at about 55 m/s); a pinprick twice, through Aδ
fibres at 58 ms and C fibres at 810 ms (0.8 m at about 15 and 1 m/s), which is why a
pinprick hurts twice ("first and second pain"). Tested: the primary cortex answers a
light in 35–80 ms (measured about 40–60 ms in monkey V1, Schmolesky et al. 1998), a
sound in 8–30 ms (A1 about 10–15 ms) and a touch in 16–32 ms (the N20 of
somatosensory evoked potentials), each later area after the one before.

**Deciding and pressing.** The premotor area's firing above its resting rate feeds a
leaky evidence accumulator (100 ms time constant; Usher and McClelland 2001). At a
bound it sends a 25 ms command to M1, and the button goes down 100 ms after M1 fires
(the motor time from cortex to finger; Evarts 1966; Botwinick and Thompson 1966).
Tested: a light is answered in 150–300 ms (model about 180 ms), a sound in 110–240 ms
(about 140 ms) and at least 15 ms faster than a light, as in people (about 190 and
160 ms); fainter stimuli are answered more slowly (Piéron's law); there are no presses
without a stimulus or when not trying.

**Brain waves.** The EEG is the summed synaptic current of the cortical areas plus a
rhythm term, sampled every millisecond. The rhythms are *imposed*, not emergent: a
10 Hz alpha drive to the visual system and thalamus, strong with the eyes closed
(Berger 1929), 7 Hz theta to the hippocampus, and a 0.8 Hz slow oscillation in deep
sleep. Tested: closing the eyes makes the strongest rhythm 8–13 Hz with more than 4×
the alpha power. In sleep, cortex-to-cortex pathways are weakened to 0.25
(Massimini et al. 2005), the higher areas and thalamus get less tonic input, and the
person stops pressing. Tested: a sound still reaches A1 at over half its awake
strength but fades by more than half beyond it, as Nir et al. (2015) found.

*Simplifications:* one cell stands for very many; the areas, sizes and positions are
schematic; there is no learning, no right half, no eye movements and no attention; the
weights were tuned to match the timings above.
