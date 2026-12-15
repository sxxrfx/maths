#!/bin/sh
# Loads phase 1 into an empty store: subjects, book sections, videos, weekly template, first tests.
# Everything goes through the `maths` CLI, so this is also the example of how to add a later phase.
set -eu

if [ -n "$(maths subject list)" ]; then
  echo "store already has subjects; not seeding again" >&2
  exit 1
fi

maths subject add proofs "Proofs & Logic" --book "Velleman, How to Prove It (3rd ed.)" --role main
maths subject add la "Linear Algebra" --book "Axler, Linear Algebra Done Right (4th ed.)" --role main
maths subject add calc "Calculus" --book "Spivak, Calculus (4th ed.)" --role light

units() { subject=$1; while IFS='|' read -r label title; do maths unit add "$subject" "$label" "$title" >/dev/null; done; }

units proofs <<'UNITS'
1.1|Deductive Reasoning and Logical Connectives
1.2|Truth Tables
1.3|Variables and Sets
1.4|Operations on Sets
1.5|The Conditional and Biconditional Connectives
2.1|Quantifiers
2.2|Equivalences Involving Quantifiers
2.3|More Operations on Sets
3.1|Proof Strategies
3.2|Proofs Involving Negations and Conditionals
3.3|Proofs Involving Quantifiers
3.4|Proofs Involving Conjunctions and Biconditionals
3.5|Proofs Involving Disjunctions
3.6|Existence and Uniqueness Proofs
3.7|More Examples of Proofs
4.1|Ordered Pairs and Cartesian Products
4.2|Relations
4.3|More About Relations
4.4|Ordering Relations
4.5|Equivalence Relations
5.1|Functions
5.2|One-to-One and Onto
5.3|Inverses of Functions
5.4|Closures
5.5|Images and Inverse Images: A Research Project
6.1|Proof by Mathematical Induction
6.2|More Examples
6.3|Recursion
6.4|Strong Induction
6.5|Closures Again
7.1|Greatest Common Divisors
7.2|Prime Factorization
7.3|Modular Arithmetic
7.4|Euler's Theorem
7.5|Public-Key Cryptography
8.1|Equinumerous Sets
8.2|Countable and Uncountable Sets
8.3|The Cantor–Schröder–Bernstein Theorem
UNITS

units la <<'UNITS'
1A|Rⁿ and Cⁿ
1B|Definition of Vector Space
1C|Subspaces
2A|Span and Linear Independence
2B|Bases
2C|Dimension
3A|Vector Space of Linear Maps
3B|Null Spaces and Ranges
3C|Matrices
3D|Invertibility and Isomorphisms
3E|Products and Quotients of Vector Spaces
3F|Duality
4|Polynomials
5A|Invariant Subspaces
5B|The Minimal Polynomial
5C|Upper-Triangular Matrices
5D|Diagonalizable Operators
5E|Commuting Operators
6A|Inner Products and Norms
6B|Orthonormal Bases
6C|Orthogonal Complements and Minimization Problems
7A|Self-Adjoint and Normal Operators
7B|Spectral Theorem
7C|Positive Operators
7D|Isometries, Unitary Operators, and Matrix Factorization
7E|Singular Value Decomposition
7F|Consequences of Singular Value Decomposition
8A|Generalized Eigenvectors and Nilpotent Operators
8B|Generalized Eigenspace Decomposition
8C|Consequences of Generalized Eigenspace Decomposition
8D|Trace: A Connection Between Matrices and Operators
9A|Bilinear Forms and Quadratic Forms
9B|Alternating Multilinear Forms
9C|Determinants
9D|Tensor Products
UNITS

units calc <<'UNITS'
1|Basic Properties of Numbers
2|Numbers of Various Sorts
3|Functions
4|Graphs
5|Limits
6|Continuous Functions
7|Three Hard Theorems
8|Least Upper Bounds
9|Derivatives
10|Differentiation
11|Significance of the Derivative
12|Inverse Functions
13|Integrals
14|The Fundamental Theorem of Calculus
15|The Trigonometric Functions
16|π is Irrational
17|Planetary Motion
18|The Logarithm and Exponential Functions
19|Integration in Elementary Terms
20|Approximation by Polynomial Functions
21|e is Transcendental
22|Infinite Sequences
23|Infinite Series
24|Uniform Convergence and Power Series
25|Complex Numbers
26|Complex Functions
27|Complex Power Series
28|Fields
29|Construction of the Real Numbers
30|Uniqueness of the Real Numbers
UNITS

videos() { subject=$1; url=$2; while IFS= read -r title; do maths video add "$subject" "$title" --url "$url" >/dev/null; done; }

videos proofs "https://ocw.mit.edu/courses/6-042j-mathematics-for-computer-science-fall-2010/video_galleries/video-lectures/" <<'VIDEOS'
MIT 6.042J Lecture 1: Introduction and Proofs
MIT 6.042J Lecture 2: Induction
MIT 6.042J Lecture 3: Strong Induction
VIDEOS

videos la "https://www.3blue1brown.com/topics/linear-algebra" <<'VIDEOS'
3Blue1Brown: Vectors, what even are they?
3Blue1Brown: Linear combinations, span, and basis vectors
3Blue1Brown: Linear transformations and matrices
3Blue1Brown: Matrix multiplication as composition
3Blue1Brown: Three-dimensional linear transformations
3Blue1Brown: The determinant
3Blue1Brown: Inverse matrices, column space and null space
3Blue1Brown: Nonsquare matrices as transformations between dimensions
3Blue1Brown: Dot products and duality
3Blue1Brown: Cross products
3Blue1Brown: Cross products in the light of linear transformations
3Blue1Brown: Cramer's rule, explained geometrically
3Blue1Brown: Change of basis
3Blue1Brown: Eigenvectors and eigenvalues
3Blue1Brown: A quick trick for computing eigenvalues
3Blue1Brown: Abstract vector spaces
VIDEOS

videos calc "https://www.3blue1brown.com/topics/calculus" <<'VIDEOS'
3Blue1Brown: The essence of calculus
3Blue1Brown: The paradox of the derivative
3Blue1Brown: Derivative formulas through geometry
3Blue1Brown: Visualizing the chain rule and product rule
3Blue1Brown: What's so special about Euler's number e?
3Blue1Brown: Implicit differentiation, what's going on here?
3Blue1Brown: Limits, L'Hôpital's rule, and epsilon delta definitions
3Blue1Brown: Integration and the fundamental theorem of calculus
3Blue1Brown: What does area have to do with slope?
3Blue1Brown: Higher order derivatives
3Blue1Brown: Taylor series
VIDEOS

# Weekly template: both main subjects every study day; block 3 rotates.
for day in mon tue wed thu fri; do
  maths schedule set "$day" 1 proofs >/dev/null
  maths schedule set "$day" 2 la >/dev/null
done
maths schedule set mon 3 calc >/dev/null
maths schedule set tue 3 proofs --kind tutor >/dev/null
maths schedule set wed 3 calc >/dev/null
maths schedule set thu 3 la --kind tutor >/dev/null
maths schedule set fri 3 review >/dev/null

maths test add "Placement diagnostic (calculus, linear algebra, proofs)" --kind diagnostic >/dev/null
maths test add "Velleman chapter 1 check" --subject proofs --kind chapter >/dev/null
maths test add "Axler chapter 1 check" --subject la --kind chapter >/dev/null
maths test add "Spivak chapters 1–2 check" --subject calc --kind chapter >/dev/null

maths dashboard
