# The forecast model

`cargo run --release -p update` fetches the sources and recalculates everything. With `-- --offline` it uses the pages
saved in `.cache/raw`. `cargo run --release -p update -- backtest` repeats the tuning and the accuracy check. A normal
update reads its settings from the committed `data/<competition>/backtest.json`.

The same code runs in two places: once per update on GitHub's server, and in the visitor's browser for the live
simulation.

## Teams and uncertainty

The home log rate is intercept + home advantage + home attack − away defence. The away log rate omits home advantage.
Higher defence means fewer goals conceded. The Dixon–Coles rho adjustment redistributes probability among 0–0, 0–1, 1–0
and 1–1. Each observation has weight 2 raised to minus its age in days divided by the half-life. Independent Gaussian
penalties identify and shrink the team effects. Promoted clubs are current entrants absent from the previous Serie A
field. Their prior log attack and defence use goals for and against from earlier promoted cohorts relative to the league
rate, with half the usual precision. Without an observed earlier cohort the prior is centred at zero. Team fits use the
league's results from 2010/11 onward, in Italy from 2013/14.

After the fit every club moves 15% of the way from its fitted strength (attack plus defence) to its Elo rating, brought to
the same spread. Attack and defence share the step. Published chances and simulated seasons use the same moved strengths.

Each of 50,000 simulated seasons, always from the same random seed, draws one parameter vector from the multivariate
normal approximation using the observed penalised Hessian. A further independent Gaussian shock to each team's attack and
defence is shared across its remaining games. This models persistent future form. The sampler enforces nonnegative
low-score probabilities for each drawn rate pair. Real results stay fixed. Rankings compare points, tied-group head-to-head
points, tied-group head-to-head goal difference, overall goal difference, goals scored and a seeded lottery. Real title and
relegation ties can require a play-off.

Position probabilities are empirical frequencies. Points intervals use the 10th and 90th percentiles. Team performance
compares points actually won with the same fixtures in the pre-season simulations, in actual date order. Its tail
probability is the proportion reaching at least the observed points. The reported `preseasonRank` and `currentRank` order
clubs by expected finishing position. Match matrices integrate correlated log-rate uncertainty and drift by three-node
Gaussian quadrature per dimension, with fitted rho. Matrices retain 0–31 goals per side and renormalise. The season
sampler draws unbounded Poisson scores.

## Evaluation

Each match date is a prediction block. Team fits, expanding base frequencies and Davidson Elo ratings only see earlier
dates. The base starts with one pseudo-observation per outcome. Elo has a fixed 0.24 home advantage on the log-odds scale
and retains 80% of ratings between seasons. The benchmark's step size and draw weight minimise the log loss of 2022/23 to
2024/25. The model's own settings are the same for every league and fixed in `backtest.rs`. Brier is the sum
over three outcomes. Ranked probability score averages the two squared cumulative errors in home/draw/away order.
Intervals resample whole match dates, paired across models, 2,000 times.

The historical pre-season checks use the same settings, which were chosen on seasons up to 2021/22. The baseline
repeats the last points total or uses the earlier promoted clubs' average. Its 80% interval uses past complete team-season
errors. Missing 2024/25 results prevent an exact final-table comparison and affect the next season's baseline. Where
needed the backtest reports conservative bounds over possible points from the missing match. These per-team bounds need
not be simultaneously attainable. No missing result is imputed.

### How the settings were chosen

`cargo run --release -p update -- research FOLDER` compares variants on three leagues. The folder holds the files of
openfootball's football.json, named like `2019-20_it.1.json`. Variants were chosen on 2016/17 to 2021/22 (6,396 matches),
confirmed on 2022/23 to 2024/25 (3,188) and then scored on 2025/26 (1,066) and the running season (446). Change in log
loss against the model used until December 2026, negative is better:

| Variant | Choosing | Confirming | 2025/26 | 2026/27 | Points error before the season, confirming |
|---|---:|---:|---:|---:|---:|
| Until December 2026 | 0 | 0 | 0 | 0 | 9.15 to 9.47 |
| Longer history | −0.0012 | +0.0003 | −0.0022 | +0.0006 | 8.59 to 8.93 |
| Extra discount for each summer | +0.0001 | −0.0004 | +0.0013 | +0.0004 | 8.83 to 9.16 |
| First and second division fitted together | −0.0015 | −0.0006 | +0.0005 | +0.0007 | 8.55 to 8.88 |
| Home advantage per season | −0.0007 | +0.0005 | −0.0014 | +0.0003 | 8.59 to 8.93 |
| Recent form on top | +0.0001 | −0.0016 | +0.0003 | +0.0022 | 8.62 to 8.95 |
| Chances mixed with Elo, 25% | −0.0008 | −0.0020 | −0.0040 | −0.0019 | 8.71 to 9.03 |
| **Longer history, strengths lean 15% to Elo** | −0.0012 | −0.0011 | −0.0026 | −0.0012 | 8.62 to 8.95 |

Mixing the chances scored best per match, but the season simulation cannot use mixed chances. Leaning the strengths keeps
one model for both. It was added after the first seven variants had been scored on all periods, so its last two columns are
not a fully untouched test. The gain per match is small: the 95% interval excludes zero for the choosing seasons and
2025/26, not for the other two periods.

## Players and the matchup formula

The position prior pools distinct players' 2025/26 Serie A spells. It uses the earlier squad position, then a known
current position when needed. The prior mean is total goals divided by appearances. The Gamma prior's strength in
appearances maximises the pooled Gamma–Poisson marginal likelihood separately for each position. Unclassified players use
the labelled outfield pool. Last-season goals and appearances update this prior. Serie B goals receive an assumed 0.70
multiplier, with exposure unchanged. The inputs contain no earlier player transition panel from which to estimate this
factor before the cutoff. Current goals and appearances then update the posterior. Rate intervals are the posterior Gamma
10th and 90th percentiles. Player outperformance compares goals with the pre-season rate times current appearances. Its
upper tail includes the observed goal count under the pre-season negative binomial. Appearance data alone do not identify
a transfer-specific attack adjustment.

For an outfield player conditional on appearing, take the ordered HOME/AWAY entry from the forecast's `matchups`. Use
expHome for the home player or expAway for the away player. Let **m = currentRate × venueLambda / teamMeanLambda**, where
the denominator averages the team's scoring rate across its 19 opponents and both venues. With posterior Gamma shape
**a**, the probability of at least one goal is **1 − (1 + m/a)^(−a)**. For currentRate 0.20, shape 4, venueLambda 1.80 and
teamMeanLambda 1.50, m is 0.24 and the probability is **0.20790634**. The rate interval describes player scoring-rate
uncertainty, conditional on an appearance.

Outfield confidence is high for at least 12 current appearances and posterior coefficient of variation at most 0.35,
medium for at least 5 and CV at most 0.70, otherwise low. CV is 1 divided by the square root of shape. For goalkeepers use
csHome and expAway at home, or csAway and expHome away. These are team-level clean-sheet probability and expected goals
conceded over the match, without a goalkeeper-specific ability adjustment. Keeper confidence uses the same appearances and
CV thresholds, with the CV of the team defence multiplier from its Gaussian posterior and future drift. Missing player
statistics produce an unavailable reason. Head-to-head counts exclude own goals, and unresolved scorer identities are
listed explicitly.
