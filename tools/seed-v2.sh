#!/bin/sh
# One-off data upgrade for the v2 store: chapter titles, book covers, real video links.
# Safe to run again; every command overwrites the same values.
set -eu

cover() { maths subject cover "$1" "https://covers.openlibrary.org/b/isbn/$2-M.jpg" >/dev/null; }
cover proofs 9781108439534
cover la 9783031410253
cover calc 9780914098911

chapter() { subject=$1; title=$2; shift 2; maths unit chapter "$subject" "$title" "$@" >/dev/null; }
chapter proofs "1 Sentential logic" 1.1 1.2 1.3 1.4 1.5
chapter proofs "2 Quantificational logic" 2.1 2.2 2.3
chapter proofs "3 Proofs" 3.1 3.2 3.3 3.4 3.5 3.6 3.7
chapter proofs "4 Relations" 4.1 4.2 4.3 4.4 4.5
chapter proofs "5 Functions" 5.1 5.2 5.3 5.4 5.5
chapter proofs "6 Mathematical induction" 6.1 6.2 6.3 6.4 6.5
chapter proofs "7 Number theory" 7.1 7.2 7.3 7.4 7.5
chapter proofs "8 Infinite sets" 8.1 8.2 8.3

chapter la "1 Vector spaces" 1A 1B 1C
chapter la "2 Finite-dimensional vector spaces" 2A 2B 2C
chapter la "3 Linear maps" 3A 3B 3C 3D 3E 3F
chapter la "4 Polynomials" 4
chapter la "5 Eigenvalues and eigenvectors" 5A 5B 5C 5D 5E
chapter la "6 Inner product spaces" 6A 6B 6C
chapter la "7 Operators on inner product spaces" 7A 7B 7C 7D 7E 7F
chapter la "8 Operators on complex vector spaces" 8A 8B 8C 8D
chapter la "9 Multilinear algebra and determinants" 9A 9B 9C 9D

chapter calc "Part I Prologue" 1 2
chapter calc "Part II Foundations" 3 4 5 6 7 8
chapter calc "Part III Derivatives and integrals" 9 10 11 12 13 14 15 16 17 18 19 20 21
chapter calc "Part IV Infinite sequences and infinite series" 22 23 24 25 26 27
chapter calc "Part V Epilogue" 28 29 30

# Video ids in playlist order; the store's video ids run in the same order.
link() {
    first=$1; shift
    for youtube in "$@"; do
        maths video update "$first" --url "https://www.youtube.com/watch?v=$youtube" >/dev/null
        first=$((first + 1))
    done
}
link 1 L3LMbpZIKhQ z8HKWUWS-lA NuGDkmwEObM
link 4 fNk_zzaMoSs k7RM-ot2NWY kYB8IZa5AuE XkY2DOUCWMU rHLEWRxRGiM Ip3X9LOh2dk uQhTuRlWMxw \
    v8VSDg_WQlA LyGKycYT2v0 eu6i7WJeinw BaM7OCEm3G0 jBsC34PxzoM P2LTAUO1TdA PFDu9oVAE-g \
    e50Bj7jn9IQ TgKwz5Ikpc8
link 20 WUvTyaaNkzM 9vKqVkMQHKk S0_qX4VJhMQ YG15m2VwSjA m2MIpDrF7Es qb40J4N1fa4 kfF40MiS7zA \
    rfG8ce4nNh0 FnJqaIESC2s BLkz5LGWihw 3d6DsjIBzJ4
echo "v2 data applied"
