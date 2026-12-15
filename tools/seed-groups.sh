#!/bin/sh
# Adds Group Theory, the second light subject of phase 1: Judson's sections (chapters 1-6 and 9-15),
# its lectures, its cover and its Wednesday block. Run it after seed.sh and seed-v2.sh.
set -eu

maths subject add groups 'Group Theory' --book 'Judson, Abstract Algebra: Theory and Applications (2026 ed.)' --role light >/dev/null
maths unit add groups 1.1 'A Short Note on Proofs' --chapter '1 Preliminaries' >/dev/null
maths unit add groups 1.2 'Sets and Equivalence Relations' --chapter '1 Preliminaries' >/dev/null
maths unit add groups 2.1 'Mathematical Induction' --chapter '2 The Integers' >/dev/null
maths unit add groups 2.2 'The Division Algorithm' --chapter '2 The Integers' >/dev/null
maths unit add groups 3.1 'Integer Equivalence Classes and Symmetries' --chapter '3 Groups' >/dev/null
maths unit add groups 3.2 'Definitions and Examples' --chapter '3 Groups' >/dev/null
maths unit add groups 3.3 Subgroups --chapter '3 Groups' >/dev/null
maths unit add groups 4.1 'Cyclic Subgroups' --chapter '4 Cyclic Groups' >/dev/null
maths unit add groups 4.2 'Multiplicative Group of Complex Numbers' --chapter '4 Cyclic Groups' >/dev/null
maths unit add groups 4.3 'The Method of Repeated Squares' --chapter '4 Cyclic Groups' >/dev/null
maths unit add groups 5.1 'Definitions and Notation' --chapter '5 Permutation Groups' >/dev/null
maths unit add groups 5.2 'Dihedral Groups' --chapter '5 Permutation Groups' >/dev/null
maths unit add groups 6.1 Cosets --chapter '6 Cosets and Lagrange'"'"'s Theorem' >/dev/null
maths unit add groups 6.2 'Lagrange'"'"'s Theorem' --chapter '6 Cosets and Lagrange'"'"'s Theorem' >/dev/null
maths unit add groups 6.3 'Fermat'"'"'s and Euler'"'"'s Theorems' --chapter '6 Cosets and Lagrange'"'"'s Theorem' >/dev/null
maths unit add groups 9.1 'Definition and Examples' --chapter '9 Isomorphisms' >/dev/null
maths unit add groups 9.2 'Direct Products' --chapter '9 Isomorphisms' >/dev/null
maths unit add groups 10.1 'Factor Groups and Normal Subgroups' --chapter '10 Normal Subgroups and Factor Groups' >/dev/null
maths unit add groups 10.2 'The Simplicity of the Alternating Group' --chapter '10 Normal Subgroups and Factor Groups' >/dev/null
maths unit add groups 11.1 'Group Homomorphisms' --chapter '11 Homomorphisms' >/dev/null
maths unit add groups 11.2 'The Isomorphism Theorems' --chapter '11 Homomorphisms' >/dev/null
maths unit add groups 12.1 'Matrix Groups' --chapter '12 Matrix Groups and Symmetry' >/dev/null
maths unit add groups 12.2 Symmetry --chapter '12 Matrix Groups and Symmetry' >/dev/null
maths unit add groups 13.1 'Finite Abelian Groups' --chapter '13 The Structure of Groups' >/dev/null
maths unit add groups 13.2 'Solvable Groups' --chapter '13 The Structure of Groups' >/dev/null
maths unit add groups 14.1 'Groups Acting on Sets' --chapter '14 Group Actions' >/dev/null
maths unit add groups 14.2 'The Class Equation' --chapter '14 Group Actions' >/dev/null
maths unit add groups 14.3 'Burnside'"'"'s Counting Theorem' --chapter '14 Group Actions' >/dev/null
maths unit add groups 15.1 'The Sylow Theorems' --chapter '15 The Sylow Theorems' >/dev/null
maths unit add groups 15.2 'Examples and Applications' --chapter '15 The Sylow Theorems' >/dev/null
maths video add groups '3Blue1Brown: Group theory, abstraction, and the 196,883-dimensional monster' --url 'https://www.youtube.com/watch?v=mH0oCDa74tE' >/dev/null
maths video add groups 'Socratica: Group Definition (expanded)' --url 'https://www.youtube.com/watch?v=g7L_r6zw4-c' --unit 3.2 >/dev/null
maths video add groups 'Macauley, Visual Group Theory 1.1: What is a group?' --url 'https://www.youtube.com/watch?v=UwTQdOop-nU' --unit 3.1 >/dev/null
maths video add groups 'Gross, Harvard Math 122 lecture 1: Abstract Algebra' --url 'https://www.youtube.com/watch?v=VdLhQs_y_E8' --unit 3.2 >/dev/null
maths subject cover groups https://judsonbooks.org/wp-content/uploads/2026/08/71YZC7zwcLL._SY522_.jpg >/dev/null
maths schedule set wed 3 groups >/dev/null
echo "group theory added"
