# Balance batch

- Combat data: `b8ef9ad461fa0be1`
- Command: `cargo run --release -p arena-headless --locked -- balance --seeds 1-8 --brief --out docs/balance/2026-12-15-all-classes.md`
- Classes: gladiator, nightblade, sunwarden, necromancer, plaguedoctor, riftcaller, wildkeeper, bloodbinder, tidesinger
- Formats: 1v1, 2v2; seeds 1-8; 4 matches a seed; round limit 180 s; Colosseum
- 162 matchups, 5184 matches

Rates are per player over whole matches; control is seconds a player spent under it a match, overlapping controls counted once (hard: stun, incapacitate, fear; other: silence, root, disarm); draws are time-limit and mutual. Per-class rows count matches against other classes only, from whichever sides they played; the mirror is side 0's W-L-D. Win and draw percentages count every match, draws included (wins / W+L+D); the sides table's share counts decided matches only (side 0 wins / side 0 + side 1 wins). See docs/BALANCE.md.

## Sides

Side 0's W-L-D against side 1 over every matchup, and its share of the decided matches: a bias of the rules, the map or the bots between the sides shows here (about 50% when there is none).

| format | cross-class side 0-side 1-draws | side 0 of decided | mirrors side 0-side 1-draws | side 0 of decided |
| ------ | ------------------------------: | ----------------: | --------------------------: | ----------------: |
| 1v1    |                   1041-1072-191 |               49% |                   72-53-163 |               58% |
| 2v2    |                   1005-1065-234 |               49% |                   85-107-96 |               44% |

## Per class, 1v1

| class        | games |       W-L-D | win | draw | len s |  DPS | HPS | hard cc dealt s | hard cc taken s | other cc dealt s | other cc taken s | mirror W-L-D |
| ------------ | ----: | ----------: | --: | ---: | ----: | ---: | --: | --------------: | --------------: | ---------------: | ---------------: | -----------: |
| gladiator    |   512 |    461-50-1 | 90% |   0% |  35.1 | 1112 |  51 |             2.1 |             3.2 |              0.0 |              1.6 |       0-0-32 |
| nightblade   |   512 |    432-79-1 | 84% |   0% |  29.2 | 1244 |  28 |             2.0 |             2.5 |              0.6 |              1.6 |       5-5-22 |
| sunwarden    |   512 |   387-124-1 | 76% |   0% |  35.3 | 1063 |  72 |             2.9 |             2.5 |              2.8 |              1.3 |      12-8-12 |
| necromancer  |   512 |  206-250-56 | 40% |  11% |  59.8 |  805 | 113 |             3.2 |             5.2 |              0.7 |              3.0 |       22-8-2 |
| plaguedoctor |   512 |   147-365-0 | 29% |   0% |  51.5 |  736 |  57 |             4.9 |             3.0 |              0.5 |              2.7 |      15-12-5 |
| riftcaller   |   512 |    67-440-5 | 13% |   1% |  53.8 |  604 |  77 |             1.2 |             4.7 |              5.2 |              2.4 |      9-13-10 |
| wildkeeper   |   512 |  239-208-65 | 47% |  13% |  73.1 |  655 | 384 |             4.8 |             5.1 |              0.5 |              3.5 |       1-0-31 |
| bloodbinder  |   512 |   47-400-65 |  9% |  13% |  65.3 |  487 | 543 |             1.8 |             5.6 |              0.9 |              3.6 |       8-7-17 |
| tidesinger   |   512 | 127-197-188 | 25% |  37% | 114.0 |  291 | 620 |            11.9 |             3.0 |             10.1 |              1.8 |       0-0-32 |

## Per class, 2v2

| class        | games |       W-L-D | win | draw | len s |  DPS | HPS | hard cc dealt s | hard cc taken s | other cc dealt s | other cc taken s | mirror W-L-D |
| ------------ | ----: | ----------: | --: | ---: | ----: | ---: | --: | --------------: | --------------: | ---------------: | ---------------: | -----------: |
| gladiator    |   512 |   389-121-2 | 76% |   0% |  41.9 | 1003 |  43 |             2.2 |             5.4 |              0.0 |              2.0 |      10-21-1 |
| nightblade   |   512 |   412-100-0 | 80% |   0% |  37.9 | 1009 |  18 |             6.2 |             3.5 |              0.9 |              1.8 |      10-21-1 |
| sunwarden    |   512 |   350-160-2 | 68% |   0% |  44.5 |  907 |  44 |             3.0 |             5.3 |              2.8 |              2.1 |      15-17-0 |
| necromancer  |   512 |   407-53-52 | 79% |  10% |  62.4 |  772 |  88 |             5.7 |             5.7 |              0.7 |              2.4 |      15-17-0 |
| plaguedoctor |   512 |   126-386-0 | 25% |   0% |  55.8 |  674 |  22 |             2.3 |             4.9 |              1.3 |              2.1 |      15-16-1 |
| riftcaller   |   512 |    17-495-0 |  3% |   0% |  54.2 |  456 |  62 |             1.9 |             5.1 |              4.4 |              1.7 |      19-13-0 |
| wildkeeper   |   512 | 148-250-114 | 29% |  22% |  91.0 |  453 | 351 |            11.2 |             7.2 |              0.8 |              3.4 |       0-0-32 |
| bloodbinder  |   512 |  89-309-114 | 17% |  22% |  83.4 |  253 | 829 |             7.1 |             6.7 |              1.3 |              3.1 |       1-2-29 |
| tidesinger   |   512 | 132-196-184 | 26% |  36% | 125.9 |  254 | 487 |            15.0 |            10.7 |              8.4 |              1.9 |       0-0-32 |

## Win matrix, 1v1

The row class's W-L-D (win % of all its matches, draws included) against the column class, over both sides where both were played (the default; `--one-side` plays the earlier class as side 0 only); the diagonal is the mirror (side 0's view).

| row vs column |       gladiator |      nightblade |        sunwarden |     necromancer |     plaguedoctor |       riftcaller |      wildkeeper |     bloodbinder |      tidesinger |
| ------------- | --------------: | --------------: | ---------------: | --------------: | ---------------: | ---------------: | --------------: | --------------: | --------------: |
| gladiator     | 0-0-32 (mirror) |    56-8-0 (88%) |    41-22-1 (64%) |   44-20-0 (69%) |    64-0-0 (100%) |    64-0-0 (100%) |   64-0-0 (100%) |   64-0-0 (100%) |   64-0-0 (100%) |
| nightblade    |    8-56-0 (12%) | 5-5-22 (mirror) |    45-19-0 (70%) |    59-4-1 (92%) |    64-0-0 (100%) |    64-0-0 (100%) |   64-0-0 (100%) |   64-0-0 (100%) |   64-0-0 (100%) |
| sunwarden     |   22-41-1 (34%) |   19-45-0 (30%) | 12-8-12 (mirror) |   28-36-0 (44%) |    64-0-0 (100%) |     62-2-0 (97%) |   64-0-0 (100%) |   64-0-0 (100%) |   64-0-0 (100%) |
| necromancer   |   20-44-0 (31%) |     4-59-1 (6%) |    36-28-0 (56%) | 22-8-2 (mirror) |    30-34-0 (47%) |    44-20-0 (69%) |     6-58-0 (9%) |    61-3-0 (95%) |     5-4-55 (8%) |
| plaguedoctor  |     0-64-0 (0%) |     0-64-0 (0%) |      0-64-0 (0%) |   34-30-0 (53%) | 15-12-5 (mirror) |    51-13-0 (80%) |   10-54-0 (16%) |   52-12-0 (81%) |     0-64-0 (0%) |
| riftcaller    |     0-64-0 (0%) |     0-64-0 (0%) |      2-62-0 (3%) |   20-44-0 (31%) |    13-51-0 (20%) | 9-13-10 (mirror) |     0-64-0 (0%) |   32-32-0 (50%) |     0-59-5 (0%) |
| wildkeeper    |     0-64-0 (0%) |     0-64-0 (0%) |      0-64-0 (0%) |    58-6-0 (91%) |    54-10-0 (84%) |    64-0-0 (100%) | 1-0-31 (mirror) |    63-0-1 (98%) |     0-0-64 (0%) |
| bloodbinder   |     0-64-0 (0%) |     0-64-0 (0%) |      0-64-0 (0%) |     3-61-0 (5%) |    12-52-0 (19%) |    32-32-0 (50%) |     0-63-1 (0%) | 8-7-17 (mirror) |     0-0-64 (0%) |
| tidesinger    |     0-64-0 (0%) |     0-64-0 (0%) |      0-64-0 (0%) |     4-5-55 (6%) |    64-0-0 (100%) |     59-0-5 (92%) |     0-0-64 (0%) |     0-0-64 (0%) | 0-0-32 (mirror) |

## Win matrix, 2v2

The row class's W-L-D (win % of all its matches, draws included) against the column class, over both sides where both were played (the default; `--one-side` plays the earlier class as side 0 only); the diagonal is the mirror (side 0's view).

| row vs column |        gladiator |       nightblade |        sunwarden |      necromancer |     plaguedoctor |       riftcaller |      wildkeeper |     bloodbinder |      tidesinger |
| ------------- | ---------------: | ---------------: | ---------------: | ---------------: | ---------------: | ---------------: | --------------: | --------------: | --------------: |
| gladiator     | 10-21-1 (mirror) |    35-29-0 (55%) |    40-24-0 (62%) |     7-57-0 (11%) |     63-1-0 (98%) |    64-0-0 (100%) |    55-9-0 (86%) |   64-0-0 (100%) |    61-1-2 (95%) |
| nightblade    |    29-35-0 (45%) | 10-21-1 (mirror) |    40-24-0 (62%) |    23-41-0 (36%) |    64-0-0 (100%) |    64-0-0 (100%) |   64-0-0 (100%) |   64-0-0 (100%) |   64-0-0 (100%) |
| sunwarden     |    24-40-0 (38%) |    24-40-0 (38%) | 15-17-0 (mirror) |      2-62-0 (3%) |    53-11-0 (83%) |    64-0-0 (100%) |    57-7-0 (89%) |   64-0-0 (100%) |    62-0-2 (97%) |
| necromancer   |     57-7-0 (89%) |    41-23-0 (64%) |     62-2-0 (97%) | 15-17-0 (mirror) |     56-8-0 (88%) |    64-0-0 (100%) |   54-10-0 (84%) |   64-0-0 (100%) |    9-3-52 (14%) |
| plaguedoctor  |      1-63-0 (2%) |      0-64-0 (0%) |    11-53-0 (17%) |     8-56-0 (12%) | 15-16-1 (mirror) |    48-16-0 (75%) |   20-44-0 (31%) |   38-26-0 (59%) |     0-64-0 (0%) |
| riftcaller    |      0-64-0 (0%) |      0-64-0 (0%) |      0-64-0 (0%) |      0-64-0 (0%) |    16-48-0 (25%) | 19-13-0 (mirror) |     0-64-0 (0%) |     1-63-0 (2%) |     0-64-0 (0%) |
| wildkeeper    |     9-55-0 (14%) |      0-64-0 (0%) |     7-57-0 (11%) |    10-54-0 (16%) |    44-20-0 (69%) |    64-0-0 (100%) | 0-0-32 (mirror) |   14-0-50 (22%) |     0-0-64 (0%) |
| bloodbinder   |      0-64-0 (0%) |      0-64-0 (0%) |      0-64-0 (0%) |      0-64-0 (0%) |    26-38-0 (41%) |     63-1-0 (98%) |    0-14-50 (0%) | 1-2-29 (mirror) |     0-0-64 (0%) |
| tidesinger    |      1-61-2 (2%) |      0-64-0 (0%) |      0-62-2 (0%) |      3-9-52 (5%) |    64-0-0 (100%) |    64-0-0 (100%) |     0-0-64 (0%) |     0-0-64 (0%) | 0-0-32 (mirror) |

## Every matchup

| matchup (A vs B)             | fmt | games |   A-B | draws | len s | A kill s | B kill s | A DPS | B DPS | A HPS | B HPS |
| ---------------------------- | --: | ----: | ----: | ----: | ----: | -------: | -------: | ----: | ----: | ----: | ----: |
| gladiator vs gladiator       | 1v1 |    32 |   0-0 |    32 |  30.5 |     30.5 |     30.5 |  1181 |  1181 |    98 |    98 |
| gladiator vs gladiator       | 2v2 |    32 | 10-21 |     1 |  32.5 |     28.0 |     29.7 |   970 |  1009 |    76 |    71 |
| gladiator vs nightblade      | 1v1 |    32 |  29-3 |     0 |  26.0 |     25.8 |     28.2 |  1183 |  1078 |   112 |    48 |
| gladiator vs nightblade      | 2v2 |    32 | 16-16 |     0 |  31.1 |     26.5 |     27.9 |   936 |  1022 |    75 |    34 |
| nightblade vs gladiator      | 1v1 |    32 |  5-27 |     0 |  26.2 |     28.3 |     25.8 |  1084 |  1169 |    50 |   111 |
| nightblade vs gladiator      | 2v2 |    32 | 13-19 |     0 |  29.5 |     25.5 |     25.9 |  1084 |   970 |    35 |    76 |
| gladiator vs sunwarden       | 1v1 |    32 | 21-10 |     1 |  28.0 |     27.9 |     28.0 |  1124 |  1049 |    95 |   110 |
| gladiator vs sunwarden       | 2v2 |    32 | 20-12 |     0 |  31.2 |     26.8 |     25.8 |   897 |   928 |    70 |    49 |
| sunwarden vs gladiator       | 1v1 |    32 | 12-20 |     0 |  28.0 |     27.4 |     28.3 |  1102 |  1115 |   112 |    92 |
| sunwarden vs gladiator       | 2v2 |    32 | 12-20 |     0 |  30.8 |     24.8 |     27.6 |   935 |   889 |    39 |    65 |
| gladiator vs necromancer     | 1v1 |    32 | 21-11 |     0 |  39.1 |     38.6 |     40.2 |   880 |   839 |    75 |    99 |
| gladiator vs necromancer     | 2v2 |    32 |  5-27 |     0 |  31.5 |     28.9 |     26.1 |   898 |  1121 |    85 |    73 |
| necromancer vs gladiator     | 1v1 |    32 |  9-23 |     0 |  37.6 |     36.6 |     38.0 |   825 |   912 |   101 |    79 |
| necromancer vs gladiator     | 2v2 |    32 |  30-2 |     0 |  28.8 |     24.1 |     28.8 |  1237 |   836 |    58 |    95 |
| gladiator vs plaguedoctor    | 1v1 |    32 |  32-0 |     0 |  30.8 |     30.8 |        - |  1045 |   738 |    84 |    70 |
| gladiator vs plaguedoctor    | 2v2 |    32 |  31-1 |     0 |  29.6 |     22.4 |     31.0 |  1038 |   601 |    35 |    25 |
| plaguedoctor vs gladiator    | 1v1 |    32 |  0-32 |     0 |  30.1 |        - |     30.1 |   732 |  1063 |    65 |    81 |
| plaguedoctor vs gladiator    | 2v2 |    32 |  0-32 |     0 |  30.3 |        - |     22.9 |   589 |  1014 |    22 |    42 |
| gladiator vs riftcaller      | 1v1 |    32 |  32-0 |     0 |  30.6 |     30.6 |        - |  1049 |   190 |     0 |    68 |
| gladiator vs riftcaller      | 2v2 |    32 |  32-0 |     0 |  32.5 |     28.0 |        - |   987 |   314 |    10 |    59 |
| riftcaller vs gladiator      | 1v1 |    32 |  0-32 |     0 |  29.4 |        - |     29.4 |   153 |  1073 |    51 |     0 |
| riftcaller vs gladiator      | 2v2 |    32 |  0-32 |     0 |  32.4 |        - |     27.5 |   323 |   993 |    59 |    11 |
| gladiator vs wildkeeper      | 1v1 |    32 |  32-0 |     0 |  40.0 |     40.0 |        - |  1321 |   548 |    68 |   450 |
| gladiator vs wildkeeper      | 2v2 |    32 |  28-4 |     0 |  47.9 |     39.4 |     47.6 |  1173 |   520 |    67 |   475 |
| wildkeeper vs gladiator      | 1v1 |    32 |  0-32 |     0 |  41.5 |        - |     41.5 |   548 |  1321 |   461 |    70 |
| wildkeeper vs gladiator      | 2v2 |    32 |  5-27 |     0 |  51.0 |     51.3 |     40.1 |   520 |  1131 |   504 |    72 |
| gladiator vs bloodbinder     | 1v1 |    32 |  32-0 |     0 |  43.9 |     43.9 |        - |  1241 |   340 |     9 |   709 |
| gladiator vs bloodbinder     | 2v2 |    32 |  32-0 |     0 |  39.6 |     35.8 |        - |  1162 |   161 |     0 |   930 |
| bloodbinder vs gladiator     | 1v1 |    32 |  0-32 |     0 |  42.1 |        - |     42.1 |   326 |  1231 |   675 |    10 |
| bloodbinder vs gladiator     | 2v2 |    32 |  0-32 |     0 |  38.6 |        - |     34.7 |   151 |  1135 |   913 |     0 |
| gladiator vs tidesinger      | 1v1 |    32 |  32-0 |     0 |  44.3 |     44.3 |        - |  1021 |   354 |     0 |   343 |
| gladiator vs tidesinger      | 2v2 |    32 |  29-1 |     2 |  91.7 |     70.2 |    149.6 |   961 |   202 |    26 |   649 |
| tidesinger vs gladiator      | 1v1 |    32 |  0-32 |     0 |  43.9 |        - |     43.9 |   361 |  1015 |   331 |     0 |
| tidesinger vs gladiator      | 2v2 |    32 |  0-32 |     0 |  93.8 |    143.8 |     77.8 |   205 |   955 |   634 |    27 |
| nightblade vs nightblade     | 1v1 |    32 |   5-5 |    22 |  35.8 |     36.2 |     36.5 |   881 |   881 |    56 |    56 |
| nightblade vs nightblade     | 2v2 |    32 | 10-21 |     1 |  33.0 |     28.6 |     28.9 |   854 |   900 |    39 |    36 |
| nightblade vs sunwarden      | 1v1 |    32 | 21-11 |     0 |  28.3 |     29.8 |     25.5 |  1093 |   961 |    49 |   104 |
| nightblade vs sunwarden      | 2v2 |    32 | 18-14 |     0 |  36.2 |     31.2 |     30.1 |   759 |   749 |    28 |    42 |
| sunwarden vs nightblade      | 1v1 |    32 |  8-24 |     0 |  28.7 |     25.3 |     29.8 |   967 |  1086 |   102 |    48 |
| sunwarden vs nightblade      | 2v2 |    32 | 10-22 |     0 |  35.4 |     33.1 |     29.5 |   681 |   792 |    39 |    25 |
| nightblade vs necromancer    | 1v1 |    32 |  29-2 |     1 |  38.1 |     37.8 |     39.2 |   910 |   673 |    54 |    92 |
| nightblade vs necromancer    | 2v2 |    32 |  8-24 |     0 |  41.6 |     31.8 |     33.7 |   729 |   740 |    43 |    50 |
| necromancer vs nightblade    | 1v1 |    32 |  2-30 |     0 |  39.8 |     40.7 |     39.7 |   670 |   878 |    87 |    51 |
| necromancer vs nightblade    | 2v2 |    32 | 17-15 |     0 |  43.3 |     36.7 |     34.6 |   646 |   728 |    42 |    39 |
| nightblade vs plaguedoctor   | 1v1 |    32 |  32-0 |     0 |  25.4 |     25.4 |        - |  1265 |   602 |    21 |    83 |
| nightblade vs plaguedoctor   | 2v2 |    32 |  32-0 |     0 |  25.2 |     18.8 |        - |  1214 |   485 |    16 |    13 |
| plaguedoctor vs nightblade   | 1v1 |    32 |  0-32 |     0 |  24.5 |        - |     24.5 |   582 |  1309 |    86 |    24 |
| plaguedoctor vs nightblade   | 2v2 |    32 |  0-32 |     0 |  26.1 |        - |     19.1 |   502 |  1173 |    16 |    17 |
| nightblade vs riftcaller     | 1v1 |    32 |  32-0 |     0 |  21.0 |     21.0 |        - |  1442 |   117 |     0 |    14 |
| nightblade vs riftcaller     | 2v2 |    32 |  32-0 |     0 |  26.1 |     22.6 |        - |  1189 |   133 |     0 |    10 |
| riftcaller vs nightblade     | 1v1 |    32 |  0-32 |     0 |  21.4 |        - |     21.4 |   134 |  1423 |    23 |     0 |
| riftcaller vs nightblade     | 2v2 |    32 |  0-32 |     0 |  26.4 |        - |     22.6 |   138 |  1187 |    18 |     0 |
| nightblade vs wildkeeper     | 1v1 |    32 |  32-0 |     0 |  37.0 |     37.0 |        - |  1506 |   498 |    27 |   543 |
| nightblade vs wildkeeper     | 2v2 |    32 |  32-0 |     0 |  38.0 |     31.2 |        - |  1294 |   397 |    21 |   392 |
| wildkeeper vs nightblade     | 1v1 |    32 |  0-32 |     0 |  38.0 |        - |     38.0 |   508 |  1474 |   537 |    35 |
| wildkeeper vs nightblade     | 2v2 |    32 |  0-32 |     0 |  38.5 |        - |     33.1 |   421 |  1268 |   398 |    24 |
| nightblade vs bloodbinder    | 1v1 |    32 |  32-0 |     0 |  24.2 |     24.2 |        - |  1537 |   290 |     0 |   543 |
| nightblade vs bloodbinder    | 2v2 |    32 |  32-0 |     0 |  32.3 |     29.9 |        - |  1108 |   136 |     0 |   679 |
| bloodbinder vs nightblade    | 1v1 |    32 |  0-32 |     0 |  24.3 |        - |     24.3 |   289 |  1517 |   529 |     0 |
| bloodbinder vs nightblade    | 2v2 |    32 |  0-32 |     0 |  33.3 |        - |     30.5 |   143 |  1109 |   702 |     0 |
| nightblade vs tidesinger     | 1v1 |    32 |  32-0 |     0 |  32.1 |     32.1 |        - |  1282 |   302 |     0 |   348 |
| nightblade vs tidesinger     | 2v2 |    32 |  32-0 |     0 |  67.1 |     53.7 |        - |   970 |   156 |     5 |   520 |
| tidesinger vs nightblade     | 1v1 |    32 |  0-32 |     0 |  32.5 |        - |     32.5 |   293 |  1273 |   350 |     0 |
| tidesinger vs nightblade     | 2v2 |    32 |  0-32 |     0 |  76.8 |        - |     62.6 |   145 |   936 |   541 |     7 |
| sunwarden vs sunwarden       | 1v1 |    32 |  12-8 |    12 |  25.4 |     25.3 |     25.7 |  1183 |  1149 |    90 |    88 |
| sunwarden vs sunwarden       | 2v2 |    32 | 15-17 |     0 |  32.9 |     26.8 |     28.0 |   748 |   786 |    58 |    58 |
| sunwarden vs necromancer     | 1v1 |    32 |  7-25 |     0 |  32.5 |     39.8 |     30.4 |   710 |   972 |    79 |    59 |
| sunwarden vs necromancer     | 2v2 |    32 |  1-31 |     0 |  28.9 |     30.5 |     24.1 |   540 |  1105 |    77 |    16 |
| necromancer vs sunwarden     | 1v1 |    32 | 11-21 |     0 |  40.3 |     36.0 |     42.5 |   702 |   790 |    88 |    82 |
| necromancer vs sunwarden     | 2v2 |    32 |  31-1 |     0 |  31.3 |     25.7 |     29.2 |  1045 |   628 |    42 |    92 |
| sunwarden vs plaguedoctor    | 1v1 |    32 |  32-0 |     0 |  30.6 |     30.6 |        - |  1047 |   482 |    99 |    66 |
| sunwarden vs plaguedoctor    | 2v2 |    32 |  28-4 |     0 |  35.0 |     25.4 |     30.4 |   860 |   591 |    64 |    13 |
| plaguedoctor vs sunwarden    | 1v1 |    32 |  0-32 |     0 |  30.5 |        - |     30.5 |   478 |  1052 |    69 |   106 |
| plaguedoctor vs sunwarden    | 2v2 |    32 |  7-25 |     0 |  34.7 |     30.0 |     26.0 |   604 |   848 |    19 |    59 |
| sunwarden vs riftcaller      | 1v1 |    32 |  31-1 |     0 |  32.7 |     32.8 |     29.7 |   989 |   328 |    36 |    80 |
| sunwarden vs riftcaller      | 2v2 |    32 |  32-0 |     0 |  34.6 |     28.1 |        - |   917 |   239 |    15 |    49 |
| riftcaller vs sunwarden      | 1v1 |    32 |  1-31 |     0 |  33.2 |     32.6 |     33.2 |   379 |   975 |    78 |    43 |
| riftcaller vs sunwarden      | 2v2 |    32 |  0-32 |     0 |  34.7 |        - |     29.0 |   216 |   923 |    56 |     9 |
| sunwarden vs wildkeeper      | 1v1 |    32 |  32-0 |     0 |  46.3 |     46.3 |        - |  1344 |   430 |    48 |   512 |
| sunwarden vs wildkeeper      | 2v2 |    32 |  28-4 |     0 |  58.1 |     46.0 |     68.6 |  1033 |   361 |    82 |   495 |
| wildkeeper vs sunwarden      | 1v1 |    32 |  0-32 |     0 |  47.1 |        - |     47.1 |   432 |  1323 |   504 |    53 |
| wildkeeper vs sunwarden      | 2v2 |    32 |  3-29 |     0 |  60.0 |     64.0 |     50.1 |   344 |  1035 |   496 |    82 |
| sunwarden vs bloodbinder     | 1v1 |    32 |  32-0 |     0 |  37.6 |     37.6 |        - |  1166 |   272 |    31 |   528 |
| sunwarden vs bloodbinder     | 2v2 |    32 |  32-0 |     0 |  45.2 |     40.4 |        - |  1098 |   111 |     0 |   909 |
| bloodbinder vs sunwarden     | 1v1 |    32 |  0-32 |     0 |  35.0 |        - |     35.0 |   254 |  1222 |   533 |    37 |
| bloodbinder vs sunwarden     | 2v2 |    32 |  0-32 |     0 |  41.4 |        - |     36.3 |   122 |  1104 |   828 |     0 |
| sunwarden vs tidesinger      | 1v1 |    32 |  32-0 |     0 |  43.5 |     43.5 |        - |  1044 |   283 |    81 |   354 |
| sunwarden vs tidesinger      | 2v2 |    32 |  30-0 |     2 |  89.8 |     71.0 |        - |   916 |   146 |    35 |   590 |
| tidesinger vs sunwarden      | 1v1 |    32 |  0-32 |     0 |  42.0 |        - |     42.0 |   282 |  1055 |   340 |    66 |
| tidesinger vs sunwarden      | 2v2 |    32 |  0-32 |     0 |  85.3 |        - |     68.6 |   141 |   927 |   573 |    32 |
| necromancer vs necromancer   | 1v1 |    32 |  22-8 |     2 |  41.3 |     39.8 |     43.2 |   858 |   817 |   113 |   108 |
| necromancer vs necromancer   | 2v2 |    32 | 15-17 |     0 |  52.1 |     40.3 |     41.5 |   719 |   716 |    98 |    89 |
| necromancer vs plaguedoctor  | 1v1 |    32 | 15-17 |     0 |  39.2 |     38.9 |     39.5 |   772 |   806 |    61 |    61 |
| necromancer vs plaguedoctor  | 2v2 |    32 |  28-4 |     0 |  39.1 |     28.5 |     36.1 |   789 |   689 |    87 |    42 |
| plaguedoctor vs necromancer  | 1v1 |    32 | 17-15 |     0 |  39.3 |     39.2 |     39.4 |   830 |   759 |    58 |    81 |
| plaguedoctor vs necromancer  | 2v2 |    32 |  4-28 |     0 |  40.7 |     36.4 |     27.2 |   660 |   763 |    36 |    90 |
| necromancer vs riftcaller    | 1v1 |    32 |  25-7 |     0 |  38.9 |     37.4 |     44.0 |   820 |   656 |   108 |    72 |
| necromancer vs riftcaller    | 2v2 |    32 |  32-0 |     0 |  41.2 |     35.1 |        - |   783 |   497 |    85 |    53 |
| riftcaller vs necromancer    | 1v1 |    32 | 13-19 |     0 |  42.7 |     44.1 |     41.7 |   713 |   735 |    70 |   115 |
| riftcaller vs necromancer    | 2v2 |    32 |  0-32 |     0 |  41.6 |     35.5 |     35.7 |   519 |   774 |    51 |    84 |
| necromancer vs wildkeeper    | 1v1 |    32 |  3-29 |     0 |  72.0 |     75.9 |     71.6 |   738 |   599 |   163 |   484 |
| necromancer vs wildkeeper    | 2v2 |    32 |  25-7 |     0 |  95.8 |     72.9 |     91.4 |   862 |   384 |   122 |   527 |
| wildkeeper vs necromancer    | 1v1 |    32 |  29-3 |     0 |  78.4 |     76.7 |     94.2 |   561 |   725 |   497 |   167 |
| wildkeeper vs necromancer    | 2v2 |    32 |  3-29 |     0 |  91.4 |     92.8 |     71.6 |   376 |   886 |   502 |   119 |
| necromancer vs bloodbinder   | 1v1 |    32 |  30-2 |     0 |  37.1 |     35.4 |     62.4 |  1185 |   469 |    69 |   578 |
| necromancer vs bloodbinder   | 2v2 |    32 |  32-0 |     0 |  50.8 |     40.4 |     91.9 |   765 |   208 |    23 |   639 |
| bloodbinder vs necromancer   | 1v1 |    32 |  1-31 |     0 |  35.1 |     57.5 |     34.4 |   464 |  1220 |   570 |    60 |
| bloodbinder vs necromancer   | 2v2 |    32 |  0-32 |     0 |  48.1 |        - |     36.5 |   223 |   771 |   587 |    30 |
| necromancer vs tidesinger    | 1v1 |    32 |   3-1 |    28 | 169.8 |     76.9 |    162.3 |   779 |   249 |   125 |   727 |
| necromancer vs tidesinger    | 2v2 |    32 |   5-2 |    25 | 170.5 |    114.7 |    143.7 |   628 |   223 |   109 |   567 |
| tidesinger vs necromancer    | 1v1 |    32 |   3-2 |    27 | 176.9 |    158.7 |    163.2 |   248 |   801 |   755 |   126 |
| tidesinger vs necromancer    | 2v2 |    32 |   1-4 |    27 | 173.7 |    154.2 |    114.5 |   234 |   596 |   542 |   115 |
| plaguedoctor vs plaguedoctor | 1v1 |    32 | 15-12 |     5 |  50.4 |     50.2 |     51.6 |   610 |   598 |    59 |    55 |
| plaguedoctor vs plaguedoctor | 2v2 |    32 | 15-16 |     1 |  45.0 |     34.9 |     34.7 |   630 |   618 |    30 |    37 |
| plaguedoctor vs riftcaller   | 1v1 |    32 |  24-8 |     0 |  45.6 |     44.6 |     48.7 |   691 |   563 |    85 |    51 |
| plaguedoctor vs riftcaller   | 2v2 |    32 | 21-11 |     0 |  45.5 |     37.1 |     35.4 |   670 |   535 |    49 |    50 |
| riftcaller vs plaguedoctor   | 1v1 |    32 |  5-27 |     0 |  48.2 |     57.7 |     46.5 |   559 |   676 |    57 |    89 |
| riftcaller vs plaguedoctor   | 2v2 |    32 |  5-27 |     0 |  45.9 |     34.9 |     36.8 |   555 |   701 |    53 |    62 |
| plaguedoctor vs wildkeeper   | 1v1 |    32 |  5-27 |     0 |  65.6 |     59.7 |     66.7 |   825 |   472 |    27 |   448 |
| plaguedoctor vs wildkeeper   | 2v2 |    32 | 10-22 |     0 |  76.8 |     50.5 |     63.6 |   858 |   362 |    17 |   495 |
| wildkeeper vs plaguedoctor   | 1v1 |    32 |  27-5 |     0 |  65.6 |     65.5 |     66.0 |   480 |   840 |   456 |    37 |
| wildkeeper vs plaguedoctor   | 2v2 |    32 | 22-10 |     0 |  79.2 |     64.6 |     58.8 |   374 |   835 |   498 |    19 |
| plaguedoctor vs bloodbinder  | 1v1 |    32 |  27-5 |     0 |  56.4 |     55.9 |     59.0 |   861 |   505 |    93 |   383 |
| plaguedoctor vs bloodbinder  | 2v2 |    32 | 15-17 |     0 |  81.5 |     58.9 |     78.1 |   764 |   282 |    11 |  1034 |
| bloodbinder vs plaguedoctor  | 1v1 |    32 |  7-25 |     0 |  59.2 |     61.2 |     58.7 |   495 |   831 |   395 |    92 |
| bloodbinder vs plaguedoctor  | 2v2 |    32 |  9-23 |     0 |  88.6 |     90.8 |     65.1 |   252 |   790 |  1026 |    10 |
| plaguedoctor vs tidesinger   | 1v1 |    32 |  0-32 |     0 | 115.0 |        - |    115.0 |   712 |   286 |    25 |   679 |
| plaguedoctor vs tidesinger   | 2v2 |    32 |  0-32 |     0 | 107.3 |     80.0 |     85.1 |   540 |   297 |    17 |   526 |
| tidesinger vs plaguedoctor   | 1v1 |    32 |  32-0 |     0 | 118.5 |    118.5 |        - |   285 |   726 |   692 |    32 |
| tidesinger vs plaguedoctor   | 2v2 |    32 |  32-0 |     0 | 107.2 |     87.7 |        - |   294 |   558 |   551 |    14 |
| riftcaller vs riftcaller     | 1v1 |    32 |  9-13 |    10 |  40.0 |     36.8 |     38.3 |   796 |   792 |    90 |    93 |
| riftcaller vs riftcaller     | 2v2 |    32 | 19-13 |     0 |  50.1 |     37.4 |     32.7 |   575 |   537 |    65 |    60 |
| riftcaller vs wildkeeper     | 1v1 |    32 |  0-32 |     0 |  55.7 |        - |     55.7 |   518 |   639 |   102 |   384 |
| riftcaller vs wildkeeper     | 2v2 |    32 |  0-32 |     0 |  64.3 |        - |     54.2 |   494 |   544 |    78 |   377 |
| wildkeeper vs riftcaller     | 1v1 |    32 |  32-0 |     0 |  54.6 |     54.6 |        - |   643 |   520 |   402 |    93 |
| wildkeeper vs riftcaller     | 2v2 |    32 |  32-0 |     0 |  65.1 |     54.3 |        - |   535 |   449 |   340 |    74 |
| riftcaller vs bloodbinder    | 1v1 |    32 | 14-18 |     0 |  62.1 |     59.9 |     63.7 |   996 |   543 |    88 |   635 |
| riftcaller vs bloodbinder    | 2v2 |    32 |  0-32 |     0 |  72.6 |        - |     62.4 |   580 |   478 |    65 |   916 |
| bloodbinder vs riftcaller    | 1v1 |    32 | 14-18 |     0 |  60.0 |     59.6 |     60.2 |   549 |  1029 |   627 |    87 |
| bloodbinder vs riftcaller    | 2v2 |    32 |  31-1 |     0 |  72.6 |     60.9 |     74.0 |   469 |   590 |   922 |    59 |
| riftcaller vs tidesinger     | 1v1 |    32 |  0-30 |     2 | 145.0 |        - |    142.6 |   661 |   294 |    91 |   632 |
| riftcaller vs tidesinger     | 2v2 |    32 |  0-32 |     0 | 116.6 |        - |    103.8 |   489 |   332 |    76 |   482 |
| tidesinger vs riftcaller     | 1v1 |    32 |  29-0 |     3 | 140.7 |    136.6 |        - |   292 |   688 |   656 |    81 |
| tidesinger vs riftcaller     | 2v2 |    32 |  32-0 |     0 | 115.2 |    102.1 |        - |   335 |   500 |   492 |    76 |
| wildkeeper vs wildkeeper     | 1v1 |    32 |   1-0 |    31 | 179.1 |    152.8 |        - |   662 |   643 |   531 |   558 |
| wildkeeper vs wildkeeper     | 2v2 |    32 |   0-0 |    32 | 180.0 |        - |        - |   517 |   506 |   409 |   422 |
| wildkeeper vs bloodbinder    | 1v1 |    32 |  31-0 |     1 |  90.2 |     87.3 |        - |  1050 |   389 |   304 |   927 |
| wildkeeper vs bloodbinder    | 2v2 |    32 |   8-0 |    24 | 160.8 |    101.3 |        - |   498 |   203 |   173 |   916 |
| bloodbinder vs wildkeeper    | 1v1 |    32 |  0-32 |     0 |  77.6 |        - |     77.6 |   388 |  1044 |   850 |   294 |
| bloodbinder vs wildkeeper    | 2v2 |    32 |   0-6 |    26 | 168.6 |        - |    109.9 |   202 |   494 |   923 |   171 |
| wildkeeper vs tidesinger     | 1v1 |    32 |   0-0 |    32 | 180.0 |        - |        - |   692 |   300 |   268 |   657 |
| wildkeeper vs tidesinger     | 2v2 |    32 |   0-0 |    32 | 180.0 |        - |        - |   467 |   306 |   270 |   448 |
| tidesinger vs wildkeeper     | 1v1 |    32 |   0-0 |    32 | 180.0 |        - |        - |   299 |   686 |   652 |   270 |
| tidesinger vs wildkeeper     | 2v2 |    32 |   0-0 |    32 | 180.0 |        - |        - |   306 |   494 |   470 |   268 |
| bloodbinder vs bloodbinder   | 1v1 |    32 |   8-7 |    17 | 158.1 |    150.2 |    114.0 |   797 |   797 |   735 |   735 |
| bloodbinder vs bloodbinder   | 2v2 |    32 |   1-2 |    29 | 174.4 |     97.9 |    126.3 |   306 |   346 |   824 |   753 |
| bloodbinder vs tidesinger    | 1v1 |    32 |   0-0 |    32 | 180.0 |        - |        - |   630 |   309 |   359 |   596 |
| bloodbinder vs tidesinger    | 2v2 |    32 |   0-0 |    32 | 180.0 |        - |        - |   288 |   280 |   670 |   275 |
| tidesinger vs bloodbinder    | 1v1 |    32 |   0-0 |    32 | 180.0 |        - |        - |   312 |   616 |   582 |   361 |
| tidesinger vs bloodbinder    | 2v2 |    32 |   0-0 |    32 | 180.0 |        - |        - |   267 |   287 |   274 |   666 |
| tidesinger vs tidesinger     | 1v1 |    32 |   0-0 |    32 | 180.0 |        - |        - |   442 |   447 |   438 |   434 |
| tidesinger vs tidesinger     | 2v2 |    32 |   0-0 |    32 | 180.0 |        - |        - |   366 |   367 |   360 |   358 |
