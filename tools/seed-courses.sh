#!/bin/sh
# Loads the curriculum into the store: 42 courses in five phases, each matched to a Harvard course.
# Run it after seed.sh and seed-v2.sh, which add the subjects the first courses link to. Then
# `maths resource import resources/catalogue.json` adds the books and lectures for every course.
set -eu

if [ -n "$(maths course list --json | tr -d '[] \n')" ]; then
  echo "store already has courses; not seeding again" >&2
  exit 1
fi

maths course add proofs 'Proofs & Logic' --phase 1 --strand foundations --harvard 'Math 101' --book 'Velleman, How to Prove It' --subject proofs >/dev/null
maths course add la 'Linear Algebra' --phase 1 --strand algebra --harvard 'Math 25A / Math 121' --book 'Axler, Linear Algebra Done Right' --subject la >/dev/null
maths course add calc Calculus --phase 1 --strand analysis --harvard 'Math 1A / 1B' --book 'Spivak, Calculus' --note 'Spivak is proof-based, so it goes further than Math 1A and 1B and prepares for Math 25B and 112.' --subject calc >/dev/null
maths course add groups 'Group Theory' --phase 1 --strand algebra --harvard 'Math 122 / Math 55A' --book 'Judson, Abstract Algebra: Theory and Applications' --note 'The group theory half of Math 122. Free book; Gross'"'"'s Math 122 lectures go with it.' --subject groups >/dev/null
maths course add real-analysis 'Real Analysis' --phase 2 --strand analysis --harvard 'Math 112 / Math 25B' --book 'Abbott, Understanding Analysis, then Rudin, Principles of Mathematical Analysis' --status next >/dev/null
maths course add rings 'Rings and Modules' --phase 2 --strand algebra --harvard 'Math 123' --book 'Dummit & Foote, Abstract Algebra, chapters 7 to 12' --note 'The first half of Math 123. Judson chapters 16 to 20 are a gentler start.' --status next >/dev/null
maths course add multivariable 'Multivariable Calculus' --phase 2 --strand analysis --harvard 'Math 22B / Math 21A' --book 'Hubbard & Hubbard, Vector Calculus, Linear Algebra, and Differential Forms' >/dev/null
maths course add ode 'Differential Equations' --phase 2 --strand analysis --harvard 'Math 21B / Math 118R' --book 'Tenenbaum & Pollard, Ordinary Differential Equations; Strogatz, Nonlinear Dynamics and Chaos' >/dev/null
maths course add number-theory 'Number Theory' --phase 2 --strand number-theory --harvard 'Math 124' --book 'Niven, Zuckerman & Montgomery, An Introduction to the Theory of Numbers' >/dev/null
maths course add combinatorics Combinatorics --phase 2 --strand foundations --harvard 'Math 155R' --book 'Brualdi, Introductory Combinatorics' >/dev/null
maths course add complex-analysis 'Complex Analysis' --phase 3 --strand analysis --harvard 'Math 113' --book 'Ahlfors, Complex Analysis; Stein & Shakarchi, Complex Analysis' >/dev/null
maths course add measure 'Measure and Integration' --phase 3 --strand analysis --harvard 'Math 114' --book 'Axler, Measure, Integration & Real Analysis; Royden, Real Analysis' >/dev/null
maths course add topology Topology --phase 3 --strand geometry --harvard 'Math 131' --book 'Munkres, Topology' >/dev/null
maths course add galois 'Fields and Galois Theory' --phase 3 --strand algebra --harvard 'Math 123' --book 'Dummit & Foote, chapters 13 and 14; Stewart, Galois Theory' --note 'The second half of Math 123.' >/dev/null
maths course add probability Probability --phase 3 --strand probability --harvard 'Math 154' --book 'Grimmett & Stirzaker, Probability and Random Processes; Blitzstein & Hwang, Introduction to Probability' >/dev/null
maths course add curves-surfaces 'Curves and Surfaces' --phase 3 --strand geometry --harvard 'Math 136' --book 'do Carmo, Differential Geometry of Curves and Surfaces' >/dev/null
maths course add differential-topology 'Differential Topology' --phase 3 --strand geometry --harvard 'Math 132' --book 'Guillemin & Pollack, Differential Topology' >/dev/null
maths course add pde-fourier 'PDEs and Fourier Analysis' --phase 3 --strand analysis --book 'Strauss, Partial Differential Equations; Stein & Shakarchi, Fourier Analysis' --note 'No course in Harvard'"'"'s three lists matches this one.' >/dev/null
maths course add logic 'Mathematical Logic' --phase 3 --strand logic --harvard 'Math 143 / Math 144' --book 'Enderton, A Mathematical Introduction to Logic' --note Optional. >/dev/null
maths course add number-fields 'Number Fields' --phase 3 --strand number-theory --harvard 'Math 129' --book 'Marcus, Number Fields' >/dev/null
maths course add algebraic-curves 'Algebraic Geometry: Curves' --phase 3 --strand geometry --harvard 'Math 137' --book 'Fulton, Algebraic Curves; Reid, Undergraduate Algebraic Geometry' >/dev/null
maths course add classical-geometry 'Classical Geometry' --phase 3 --strand geometry --harvard 'Math 130' --book 'Stillwell, The Four Pillars of Geometry' --note Optional. >/dev/null
maths course add functional-analysis 'Functional Analysis' --phase 4 --strand analysis --harvard 'Math 212' --book 'Conway, A Course in Functional Analysis; Brezis, Functional Analysis, Sobolev Spaces and PDE' >/dev/null
maths course add complex-analysis-2 'Advanced Complex Analysis' --phase 4 --strand analysis --harvard 'Math 213A' --book 'Ahlfors, Complex Analysis; Stein & Shakarchi, Complex Analysis' >/dev/null
maths course add graduate-algebra 'Graduate Algebra' --phase 4 --strand algebra --book 'Dummit & Foote, parts III to VI; Lang, Algebra' --note 'Harvard spreads this over Math 221 and Math 222.' >/dev/null
maths course add commutative-algebra 'Commutative Algebra' --phase 4 --strand algebra --harvard 'Math 221' --book 'Atiyah & Macdonald, Introduction to Commutative Algebra' >/dev/null
maths course add lie-groups 'Lie Groups and Lie Algebras' --phase 4 --strand algebra --harvard 'Math 222' --book 'Hall, Lie Groups, Lie Algebras, and Representations' >/dev/null
maths course add smooth-manifolds 'Smooth Manifolds' --phase 4 --strand geometry --harvard 'Math 230A' --book 'Lee, Introduction to Smooth Manifolds' >/dev/null
maths course add algebraic-topology 'Algebraic Topology' --phase 4 --strand geometry --harvard 'Math 231A' --book 'Hatcher, Algebraic Topology' >/dev/null
maths course add algebraic-geometry 'Algebraic Geometry I' --phase 4 --strand geometry --harvard 'Math 232AR' --book 'Hartshorne, Algebraic Geometry; Vakil, The Rising Sea' >/dev/null
maths course add algebraic-number-theory 'Algebraic Number Theory' --phase 4 --strand number-theory --harvard 'Math 223AR' --book 'Neukirch, Algebraic Number Theory; Milne, Algebraic Number Theory' >/dev/null
maths course add graduate-probability 'Probability with Measure Theory' --phase 4 --strand probability --book 'Durrett, Probability: Theory and Examples' --note 'No course in Harvard'"'"'s three lists matches this one.' >/dev/null
maths course add riemann-surfaces 'Riemann Surfaces' --phase 5 --strand analysis --harvard 'Math 213BR' --book 'Forster, Lectures on Riemann Surfaces' >/dev/null
maths course add riemannian-geometry 'Riemannian Geometry' --phase 5 --strand geometry --harvard 'Math 230BR' --book 'do Carmo, Riemannian Geometry' >/dev/null
maths course add algebraic-topology-2 'Advanced Algebraic Topology' --phase 5 --strand geometry --harvard 'Math 231BR' --book 'May, A Concise Course in Algebraic Topology; Bott & Tu, Differential Forms in Algebraic Topology' >/dev/null
maths course add algebraic-geometry-2 'Algebraic Geometry II' --phase 5 --strand geometry --harvard 'Math 232BR' --book 'Hartshorne, Algebraic Geometry, chapters II and III' >/dev/null
maths course add class-field-theory 'Class Field Theory' --phase 5 --strand number-theory --harvard 'Math 223BR' --book 'Milne, Class Field Theory' >/dev/null
maths course add analytic-number-theory 'Analytic Number Theory' --phase 5 --strand number-theory --harvard 'Math 229' --book 'Davenport, Multiplicative Number Theory' >/dev/null
maths course add pde-theory 'PDE Theory' --phase 5 --strand analysis --book 'Evans, Partial Differential Equations' >/dev/null
maths course add harmonic-analysis 'Harmonic Analysis' --phase 5 --strand analysis --book 'Stein, Singular Integrals; Grafakos, Classical Fourier Analysis' >/dev/null
maths course add stochastic-analysis 'Stochastic Analysis' --phase 5 --strand probability --book 'Karatzas & Shreve, Brownian Motion and Stochastic Calculus' >/dev/null
maths course add homological-algebra 'Homological Algebra' --phase 5 --strand algebra --book 'Weibel, An Introduction to Homological Algebra' >/dev/null
echo "added $(maths course list --json | grep -c '"id"') courses"
