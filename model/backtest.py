"""Date-blocked tuning and locked out-of-sample checks. Run manually."""
from collections import defaultdict
from dataclasses import asdict
from itertools import permutations, product
import os

if __name__ == "__main__":
    # These small matrix operations are faster without multithreaded BLAS startup.
    os.environ["OPENBLAS_NUM_THREADS"] = "1"

import numpy as np
from .build import DATA, read
from .players import project
from .teams import Games, Settings, SEED, fit
from .simulation import outcomes, pair_matrix, simulate
from pipeline.build_data import publication_lock,publish

METRICS = ("logLoss","rps","brier")
TUNE = (2022,2023,2024)


def losses(prob: np.ndarray, y: np.ndarray) -> np.ndarray:
    error = prob-np.eye(3)[y]
    return np.column_stack((-np.log(np.maximum(prob[np.arange(len(y)),y],1e-15)),
                            (error.cumsum(1)[:,:2]**2).mean(1),(error**2).sum(1)))


def walk_dc(g: Games, years: tuple, half: int, shrink: float, drifts: tuple) -> dict:
    forecasts = {d:[] for d in drifts}
    for year in years:
        season = g.season==year
        entrants = np.unique(np.r_[g.h[season],g.a[season]])
        prior = g.priors(year,entrants,shrink)
        warm = None
        for day in np.unique(g.day[season]):
            test = season & (g.day==day)
            f = fit(g,g.day<day,int(day),Settings(half,shrink,0),prior,warm)
            warm = f.p
            for drift in drifts:
                f.drift = drift
                forecasts[drift].append(outcomes(pair_matrix(f,g.h[test],g.a[test])))
    return {d:np.vstack(p) for d,p in forecasts.items()}


def walk_benchmarks(g: Games, k: float, draw: float) -> tuple[np.ndarray,np.ndarray]:
    rating = np.zeros(len(g.codes))
    counts = np.ones(3)
    base,elo = np.empty((len(g.day),3)),np.empty((len(g.day),3))
    previous = None
    for day in np.unique(g.day):
        test = g.day==day
        h,a,x,y = (v[test] for v in (g.h,g.a,g.x,g.y))
        year = g.season[test][0]
        if year!=previous:
            rating *= .8
            previous = year
        # Davidson's three weights, logistic scale in natural-log units.
        ratio = np.exp(.24+rating[h]-rating[a])
        weights = np.column_stack((ratio,draw*np.sqrt(ratio),np.ones(len(h))))
        prob = weights/weights.sum(1,keepdims=True)
        base[test],elo[test] = counts/counts.sum(),prob
        outcome = np.sign(y-x).astype(int)+1
        counts += np.bincount(outcome,minlength=3)
        step = k*((x>y)+.5*(x==y)-prob[:,0]-.5*prob[:,1])
        np.add.at(rating,h,step)
        np.add.at(rating,a,-step)
    return base,elo


def summarize(predictions: dict, y: np.ndarray, days: np.ndarray) -> dict:
    scores,calibration,individual = {},{},{}
    for name,prob in predictions.items():
        loss = losses(prob,y)
        individual[name] = loss
        scores[name] = dict(zip(METRICS,loss.mean(0).round(6)))
        bins = []
        for lo in np.arange(5)/5:
            row = {}
            for j,event in enumerate(("home","draw","away")):
                use = np.minimum((prob[:,j]*5).astype(int),4)==round(lo*5)
                row[event] = dict(n=int(use.sum()),predicted=round(prob[use,j].mean(),5) if use.any() else None,
                                  observed=round((y[use]==j).mean(),5) if use.any() else None)
            bins.append(dict(lower=lo,upper=round(lo+.2,1),events=row))
        calibration[name] = bins
    rng = np.random.default_rng(SEED)
    unique,idx = np.unique(days,return_inverse=True)
    sample = rng.integers(len(unique),size=(2000,len(unique)))
    n = np.bincount(idx)[sample].sum(1)
    differences = {}
    for left,right in (("dc","elo"),("dc","base"),("elo","base")):
        delta = individual[left]-individual[right]
        block = np.column_stack([np.bincount(idx,weights=v) for v in delta.T])
        interval = np.quantile(block[sample].sum(1)/n[:,None],[.025,.975],axis=0)
        differences[left+"-"+right] = {metric:dict(mean=round(delta[:,i].mean(),6),
                                        ci95=interval[:,i].round(6).tolist()) for i,metric in enumerate(METRICS)}
    return dict(matches=len(y),scores=scores,pairedDifferences=differences,calibration=calibration,
                dcBeatsEloLogLoss=bool(scores["dc"]["logLoss"]<scores["elo"]["logLoss"]))


def tables(g: Games) -> dict:
    history = {}
    for s in sorted(set(g.season)):
        sel = g.season==s
        pts,apps = defaultdict(int),defaultdict(int)
        for h,a,x,y in zip(g.h[sel],g.a[sel],g.x[sel],g.y[sel]):
            pts[h] += 3 if x>y else int(x==y)
            pts[a] += 3 if y>x else int(x==y)
            apps[h] += 1
            apps[a] += 1
        history[s] = (pts,apps)
    return history


def preseason_check(g: Games, year: int, settings: Settings, history: dict) -> dict:
    pts,apps = history[year]
    prev,prev_apps = history[year-1]
    ids = sorted(pts)
    names = [g.codes[i] for i in ids]
    start = g.day[g.season==year].min()
    f = fit(g,g.day<start,int(start),settings,g.priors(year,np.array(ids),settings.shrinkage))
    schedule = [dict(home=h,away=a,matchday=1,homeGoals=None,awayGoals=None) for h,a in permutations(names,2)]
    pred,_ = simulate(f,g.codes,names,schedule,0)
    # Empirical baseline errors use earlier complete team-seasons only.
    residuals,promoted = [],[]
    for s in sorted(v for v in history if min(history)<v<year):
        pp,aa = history[s]
        old,oa = history[s-1]
        newcomers = [pp[i] for i in pp if i not in old and aa[i]==38]
        residuals.extend(pp[i]-old[i] for i in pp if i in old and aa[i]==38 and oa[i]==38)
        if promoted:
            residuals.extend(v-np.mean(promoted) for v in newcomers)
        promoted.extend(newcomers)
    low,high = np.quantile(residuals,[.1,.9])
    result = {}
    for name in ("dc","baseline"):
        bounds,cover = [],[]
        for i in ids:
            # Give bounds if a last round is missing. Never impute an actual final table.
            start_pts = prev.get(i,np.mean(promoted))
            missing_prev = 38-prev_apps[i] if i in prev else 0
            targets = np.array([pts[i]+d for d in ([0,1,3] if apps[i]==37 else [0])])
            predictions = ([start_pts+d for d in ([0,1,3] if missing_prev else [0])]
                           if name=="baseline" else [pred[g.codes[i]]["expPoints"]])
            errs,covered = [],[]
            for value in predictions:
                interval = (value+low,value+high) if name=="baseline" else (pred[g.codes[i]]["p10"],pred[g.codes[i]]["p90"])
                errs.extend(abs(targets-value))
                covered.extend((targets>=interval[0])&(targets<=interval[1]))
            bounds.append((min(errs),max(errs)))
            cover.append((min(covered),max(covered)))
        mae,cov = np.mean(bounds,0).round(4),np.mean(cover,0).round(4)
        result[name] = dict(pointsMAE=float(mae[0]) if mae[0]==mae[1] else None,maeBounds=mae.tolist(),
                            coverage80=float(cov[0]) if cov[0]==cov[1] else None,coverageBounds=cov.tolist())
    return result


def main() -> None:
    with publication_lock(DATA):
        season,players = read("season"),read("players")
        g = Games.read(read("history"),season)
        y = np.sign(g.y-g.x).astype(int)+1
        tuning = np.isin(g.season,TUNE)
        grid = []
        for half,shrink in product((180,365),(5.,12.)):
            for drift,prob in walk_dc(g,TUNE,half,shrink,(.06,.16)).items():
                loss = losses(prob,y[tuning])[:,0]
                grid.append(dict(settings=asdict(Settings(half,shrink,drift)),logLoss=float(loss.mean()),
                                 bySeason={str(s):float(loss[g.season[tuning]==s].mean()) for s in TUNE}))
        best = Settings(**min(grid,key=lambda row:row["logLoss"])["settings"])
        candidates = []
        for k,draw in product((.09,.18,.30),(.65,.85)):
            base,elo = walk_benchmarks(g,k,draw)
            candidates.append((losses(elo[tuning],y[tuning])[:,0].mean(),k,draw))
        _,k,draw = min(candidates)
        base,elo = walk_benchmarks(g,k,draw)
        evaluation = {}
        for s in (2025,2026):
            sel = g.season==s
            prob = walk_dc(g,(s,),best.halfLife,best.shrinkage,(best.drift,))[best.drift]
            evaluation[str(s)] = summarize(dict(dc=prob,elo=elo[sel],base=base[sel]),y[sel],g.day[sel])
        history = tables(g)
        pre = {}
        for s in (2023,2024,2025):
            prior_years = [v for v in TUNE if v<s]
            chosen = min(grid,key=lambda row:np.mean([row["bySeason"][str(v)] for v in prior_years]))
            pre[str(s)] = preseason_check(g,s,Settings(**chosen["settings"]),history)
        # Player deviance uses only the two scoring rates, independent of fixture multipliers.
        neutral = {t["id"]:{o["id"]:{"expHome":1.,"expAway":1.} for o in season["teams"] if o!=t} for t in season["teams"]}
        _,player_check = project(players,season,neutral)
        result = dict(settings=asdict(best),elo=dict(k=k,draw=draw,home=.24,offseasonRetention=.8),
                      tuning=grid,eloTuning=[dict(logLoss=float(v),k=k,draw=d) for v,k,d in candidates],
                      evaluation=evaluation,preseason=pre,playerCheck=player_check)
        changed = publish(DATA,dict(backtest=result))
    print("Updated backtest." if changed else "Backtest unchanged.")


if __name__ == "__main__":
    main()
