# Singing above the vocal folds

In the web instrument, choose **Sing → Voice** and change **Clean** to a technique. Try a held “ee” on C3, then try other vowels. **Tone** gives you three controls alongside brightness. **Folds** switches between a slow replay and the spectrum.

| Technique | What to listen for | Main movement in the model |
|---|---|---|
| Clean | The existing instrument | No added motion |
| Rasp | A pitched edge | False folds close to the note rate |
| Undertone | An octave below a sustained note | False folds near half the primary rate |
| Growl | A slower pulse behind changing notes | The aryepiglottic rim and arytenoids approach each other |
| Rattle | A separate flutter, easiest to hear up high | Rocking of the arytenoids |
| Death growl | An irregular, less pitched sound | Several competing rates at both constrictions |

**Depth** moves the tissue into the air stream. At zero it releases completely. **Stiffness** is relative to each technique's starting point (100%). At fixed mass, the natural rate changes with the square root of stiffness. **Coupling** changes how much the pulsing jet and adjacent tissue influence the motion. Turning it down can let movements drift apart. The keys still control the primary note. Existing controls for breath, roughness, fry and static airway geometry keep their meanings.

The replay captures 32 ms of the simulated movement and plays it over roughly a second. White shows the primary opening. Green, amber and pink show normalized inward movements at the false folds, the rim and the arytenoids. The curves are from the same instant as the drawing. The drawing is schematic.

## How it works

Three damped mass–spring modes respond to the glottal jet and local pressure drops. They affect two places in the pharyngeal tube, near 1 and 2 cm above the glottis in the adult template. The false folds narrow the lower opening. The rim and the arytenoids share the upper one. Each acts as a thin orifice, changing the effective minimum in the existing direction-dependent jet losses. The resulting pressure feeds back to the glottis and the moving tissue on the next simulation step. There is no extra signal in the sound path.

The dynamics use normalized coordinates. Flow reduces small-signal damping and larger excursions restore it. Pulsatile forcing also changes stiffness, which permits subharmonic entrainment. A residual opening bounds the flow loss. These orifices do not change the volume or wall inertia of an entire grid cell. The model needs outgoing airflow.

The false folds use a slightly higher natural rate in **Rasp** than in **Undertone**. The pulsating air can drive them once per cycle or once every two cycles. The interval can change within a note.

The rim and the arytenoids approach each other from opposite sides. When they meet, a soft contact force pushes both back. In **Death growl**, increasing depth brings those tissues closer and separates the main vocal folds. The upper tissue can keep moving on a stream of air as the main pulse fades. This is one possible way to produce a less pitched sound in the instrument. The endoscope could not see the singer's main folds in this example.

With **Clean**, the engine skips the model. Technique edits slew in simulation time and changing tissue releases the previous movement first. These are live controls for the human voice. The web interface limits them to Sing. Saved songs, gesture records and plugin parameter IDs are unchanged.

## Evidence and limits

* [Lindestad et al., 2001](https://pubmed.ncbi.nlm.nih.gov/12269637/) describe alternating airflow pulses during a bass style of Mongolian throat singing. This motivates Undertone. [A study of Inner Mongolian singers](https://pubmed.ncbi.nlm.nih.gov/40410061/) reports that both false-fold vibration and tract resonance can contribute. [Focused overtones](https://pmc.ncbi.nlm.nih.gov/articles/PMC7064340/) can also arise from vocal tract shape alone.
* [Bailly et al., 2014](https://doi.org/10.1044/2014_JSLHR-S-12-0418) describe ventricular motion and aerodynamic interactions. [Nonlinear dynamics and chaos in a vocal-ventricular fold system](https://pubmed.ncbi.nlm.nih.gov/38386906/) studies frequency locking and desynchronization.
* [Traser et al., 2025](https://doi.org/10.1098/rsif.2025.0086) report high-speed imaging, electrical contact measurements and audio from one professional metal singer. In their growl, the upper movement stayed near 77 Hz as the main note climbed from E♭3 to B♭3. In their undertone, the two movements stayed in a 2:1 relationship. For the death growl they did not assign a musical note.
* [An MRI pilot study](https://pubmed.ncbi.nlm.nih.gov/42627765/) also found differences in tongue and larynx posture across these techniques in one singer. Vowels and anatomy matter.

This is a reduced model for a musical instrument. The performer’s note sets the nominal false-fold rate in Rasp and Undertone. The jet and local pressures determine the motion, so locking can break. In Growl, the upper modes start at fixed nominal rates. The masses, coupling, damping and opening curves are synthesis choices. The studies do not supply universal tissue parameters or validate these presets as measurements of a person. No recordings or study files are required by the instrument.

Run `cargo test -p chimera --test throat` for the bypass, movement, pitch and stability checks.
