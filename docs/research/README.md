# Research

Diorama is built as a research project: each thing it shows starts from a question, looks at
what others found, says how the answer is tested, and writes down what was measured and what
was not. This folder holds the questions and the studies. The decisions that follow from
them are in [../graphics/](../graphics/README.md), numbered as they were made.

## The question

Can a map in three dimensions make a distributed system's weak places plain at a glance, at
every distance from which one looks: where it is tight, what fails alone, and what can be
reached from outside?

It breaks down into these, each with where it stands.

| | Question | Stands | Where |
|---|---|---|---|
| Q1 | Can one tell what a thing is without reading it? | answered for forty-one shapes; no trial with people | [shapes](../graphics/shapes.md), [tokens](../graphics/tokens.md) |
| Q2 | Can one see where pressure is, and where it starts? | drawn and tested on a model of traffic; nothing measured from a real system | [traffic](../graphics/traffic.md) |
| Q3 | Can one see what fails alone, and what it takes with it? | worked out from links; every link is taken to be needed | [single points](../graphics/single-points.md) |
| Q4 | Do the colours that carry meaning hold for every kind of colour vision? | measured; one colour changed, seven weak pairs known | [colour-vision.md](colour-vision.md) |
| Q5 | Can one see what can be reached from outside, and by which way? | ~~not begun~~ since 2026-12-29: steps from outside, ways in and the way to a thing, from links alone; since 2026-12-29 also what stands on every way in to a thing (its guards); no flaws, ports or permissions | [reach](../graphics/reach.md) |
| Q6 | Does every level of zoom read, and can what is shown unfold and fold? | names, signs and opening by distance are in; ~~lists do not unfold yet~~ since 2026-12-29: every part of the card folds and long lists unfold; the map itself is not folded by hand yet | [names](../graphics/names.md), [islands](../graphics/islands.md), [card](../graphics/card.md) |
| Q7 | Is it better in a headset than on a screen, and by how much? | not tried: no headset here | [vision-pro](../vision-pro.md) |
| Q8 | Can everything that is written be read? | since 2026-12-29: every ink on a panel holds four and a half to one and panels are solid; text in the scene and the size of text are not measured | [legibility](legibility.md) |
| Q9 | Does one layout answer every question? | since 2026-12-29: no, and there are two: the city for what runs where, the country for what is fenced in by what; no trial with people | [views](../graphics/views.md) |
| Q10 | Can one get from a thing on the map to the line of code that broke in it? | since 2026-12-29: yes on the simulated cluster, from what the program printed, with no agent in it; logs of a real cluster are not read yet | [faults](../graphics/faults.md) |
| Q11 | Is a link on the map true? | since 2026-12-29: a link is checked on five rungs by reading only (configuration, services, endpoints, logs); on the simulated cluster; a real cluster and the repository are not read yet, policies never | [proof](../graphics/proof.md) |
| Q12 | Does a frame cost more when more is logged? | since 2026-12-29: no, measured on one machine: 1.9 GB of logs read at about 0.9 GB a second while the frame time stays where it was; ~~nothing is pushed down to a log store and nothing is kept by time~~ since 2026-12-30 see Q13 | [volume](volume.md) |
| Q13 | Can a lake of logs be read without reading it? | since 2026-12-30: yes against a store held in memory: asked for the lines that announce a fault and then for what follows each new one, 1 entry in 668 comes over and the faults are those that reading all of it gives; by a stretch of time; ~~no real store was asked yet~~ since 2026-12-30 Loki, Elasticsearch and CloudWatch Logs are read, each tested against a store made up from its documents; no real one was asked yet | [narrow](narrow.md) |

## How a study is done

1. **The question**, in one sentence, and what would count as an answer.
2. **What is known**: prior work, with links, and what was taken from each. What a source
   reports is its authors'; it is said when a figure was not checked here.
3. **The method**: what is built, what is measured, on what.
4. **The result**: the numbers, a frame where a picture says it, and the decision it led to.
5. **The limits**: what the method cannot show, and what would.

Three ways of testing are in use, and one is missing:

- **Of the thing itself**: a test holds a shape to its box, a ring to its place, a rule to
  its outcome. These run in the gate on every change.
- **Of the picture**: a frame is drawn and looked at, and numbers are taken from it (how many
  pixels across, how far apart two colours).
- **Of a model**: a simulated cluster with a known cause, to see whether the picture shows
  that cause.
- **Missing: of people.** Nobody has yet been timed finding a bottleneck. Until then, what
  is called plain here is plain by measure and by the prior work, not by trial.

## What others found that this rests on

| Source | What it reports | What was taken from it |
|---|---|---|
| [Ware and Franck 1996](https://scholars.unh.edu/ccom/939) | the size of a graph people can read in three dimensions grows about three times with head-coupled stereo, 2.2 times with motion alone and 1.6 with stereo alone | the map turns under the hand already; a headset is the next step and should be measured against that |
| [Irani and Ware 2003](https://hci.cs.umanitoba.ca/publications/details/diagramming-information-structures-using-3d-perceptual-primitives) | parts of diagrams made of plain shaded solids are found faster and with about half the errors | tokens: one plain solid, a colour, a sign |
| [Shneiderman 1996](https://www.cs.umd.edu/users/ben/papers/Shneiderman1997next.pdf) | overview first, zoom and filter, then details on demand | things open by distance; names give way to signs; the panel is the detail |
| [Nielsen 2006](https://www.nngroup.com/articles/progressive-disclosure/) | show what matters most first, put the rest one plain step away | the parts of the card fold under heads that stay |
| [Furnas 1986](https://www.ifs.tuwien.ac.at/~mlanzenberger/teaching/ps/ws06/stuff/p16-furnas.pdf) | a degree of interest for each part: what it matters by itself, less its distance from what is looked at | a folded part keeps its head and its count; the same measure is the one to use when the map itself folds |
| [Cooper, Harvey and Kennedy](https://www.cs.tufts.edu/comp/150FP/archive/keith-cooper/dom14.pdf), [Homer, Varikuti, Ou and McQueen 2008](https://www.cs.ksu.edu/~xou/publications/vizsec08.pdf) | the nearest place every way passes can be worked out for a whole graph at once; dominators trim attack graphs | the guards of Q5 |
| [Shneiderman and Aris 2006](https://www.cs.umd.edu/users/ben/papers/Shneiderman2006Network.pdf) | regions that stand for one attribute of the nodes make where a node lies mean something | a view chooses the attribute: belonging in the city, the network in the country |
| AppDynamics: [flow maps](https://help.splunk.com/en/appdynamics-saas/application-performance-monitoring/26.11.0/business-applications/flow-maps/types-of-flow-maps), [transaction snapshots](https://help.splunk.com/en/appdynamics-saas/application-performance-monitoring/26.3.0/business-transactions/troubleshoot-business-transaction-performance-with-transaction-snapshots/view-transaction-snapshots) | a map of tiers and calls, and a way down from a tier through one transaction to its call graph, methods and errors; by an agent in every process | the way down of Q10 ends at a method and a line too, from what was printed and with no agent |
| [OCI image annotations](https://raw.githubusercontent.com/opencontainers/image-spec/main/annotations.md) | an image can say where its source is and at which revision it was built | a call of the program's own gets the address of its line |
| [Kubernetes: EndpointSlices](https://kubernetes.io/docs/concepts/services-networking/endpoint-slices/) | each endpoint behind a service says whether it is ready | the third rung of Q11 |
| [WCAG 2.2](https://www.w3.org/TR/WCAG22/#contrast-minimum) | a contrast ratio between text and ground, and four and a half to one asked for text | the measure of Q8 |
| [The USE Method](https://www.brendangregg.com/usemethod.html) | saturation is work that cannot be served and queues | pressure is the far end's, and pulses crowd there |
| [Netflix Vizceral](https://github.com/Netflix/vizceral), [Kiali](https://v1-41.kiali.io/docs/features/topology) | traffic as moving markers, denser for a higher rate | rate as width and the closeness of pulses |
| Network weathermaps ([one](https://grafana.com/grafana/plugins/tamirsuliman-weathermap-panel/)) | a link's colour as its use on one fixed scale | pressure as colour on a scale that never changes |
| [Machado, Oliveira and Fernandes 2009](https://www.inf.ufrgs.br/~oliveira/pubs_files/CVD_Simulation/CVD_Simulation.html) | a model of what an eye without one kind of cone sees | the measure of Q4 |
| [Sheyner and Wing 2004](https://www.cs.columbia.edu/~wing/publications/SheynerWing04.pdf), [a survey of attack graphs](https://arxiv.org/pdf/2302.14479) | an attack graph is the set of ways an attacker can reach a target; building one from facts and rules scales to thousands of hosts | the starting point for Q5 |

## Studies

- 2026-12-29: [colour-vision.md](colour-vision.md), Q4.
- 2026-12-29: [../graphics/reach.md](../graphics/reach.md), Q5.
- 2026-12-29: [../graphics/card.md](../graphics/card.md), Q6 in part.
- 2026-12-29: [legibility.md](legibility.md), Q8.
- 2026-12-29: [../graphics/views.md](../graphics/views.md), Q9.
- 2026-12-29: [../graphics/faults.md](../graphics/faults.md), Q10.
- 2026-12-29: [../graphics/proof.md](../graphics/proof.md), Q11.
- 2026-12-29: [volume.md](volume.md), Q12.
- 2026-12-30: [narrow.md](narrow.md), Q13.
