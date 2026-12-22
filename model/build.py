"""Publish all forecast snapshots and player projections."""
from datetime import date
import json
import os

if __name__ == "__main__":
    # These small matrix operations are faster without multithreaded BLAS startup.
    os.environ["OPENBLAS_NUM_THREADS"] = "1"

import numpy as np
from pipeline.build_data import ROOT, publish, publication_lock
from .teams import CUTOFF, Games, Settings, fit
from .simulation import outcomes, pair_matrix, simulate
from .players import project

DATA = ROOT/"data"


def read(name: str) -> dict:
    return json.loads((DATA/(name+".json")).read_bytes())


def forecast(history: dict, season: dict, cfg: Settings, draws: int = 10000) -> dict:
    teams = sorted(t["id"] for t in season["teams"])
    matches = season["matches"]
    g = Games.read(history,season)
    ids = np.array([g.codes.index(c) for c in teams])
    prior = g.priors(2026,ids,cfg.shrinkage)
    played = [m for m in matches if m["homeGoals"] is not None]
    latest = max((m["matchday"] for m in played),default=0)
    rounds = {(g.codes.index(m["home"]),g.codes.index(m["away"])):m["matchday"] for m in played}
    md = np.array([rounds.get((h,a),0) if s==2026 else 0 for s,h,a in zip(g.season,g.h,g.a)])
    warm,snapshots = None,[]
    for k in range(latest+1):
        mask = ((g.season<2026)&(g.day<CUTOFF)) | ((g.season==2026)&(md<=k))
        when = max(CUTOFF,int(g.day[mask].max()))
        f = fit(g,mask,when,cfg,prior,warm)
        warm = f.p
        table,points = simulate(f,g.codes,teams,matches,k,draws,track=k==0)
        if k==0:
            preseason,baseline = table,points
        else:
            snapshots.append(dict(matchday=k,teams={c:{field:t[field] for field in
                                  ("expPoints","title","top4","relegation")} for c,t in table.items()}))
    pairs = {c:{} for c in teams}
    h,a = (np.array([g.codes.index(m[side]) for m in matches]) for side in ("home","away"))
    matrices = pair_matrix(f,h,a)
    probs = outcomes(matrices)
    fixtures = []
    for m,mat,proba in zip(matches,matrices,probs):
        goals = np.arange(len(mat))
        ph,pd,pa = proba.round(7)
        values = dict(pHome=ph,pDraw=pd,pAway=pa,expHome=round(mat.sum(1)@goals,6),
                      expAway=round(mat.sum(0)@goals,6))
        pairs[m["home"]][m["away"]] = dict(**values,csHome=round(mat[:,0].sum(),7),csAway=round(mat[0].sum(),7))
        if m["homeGoals"] is None:
            cells = np.unravel_index(np.argsort(-mat.ravel(),kind="stable")[:5],mat.shape)
            fixtures.append(dict(id=m["id"],**values,topScores=[[int(x),int(y),round(mat[x,y],7)] for x,y in zip(*cells)]))
    def places(t):
        return sorted(teams,key=lambda c:(t[c]["expRank"],c))
    pre_rank,now_rank = places(preseason),places(table)
    performance = {}
    for c in teams:
        path,actual = [],0
        expected = np.zeros(draws,dtype=int)
        for i,m in sorted(enumerate(matches),key=lambda item:(item[1]["date"],item[1]["matchday"],item[1]["id"])):
            if c not in (m["home"],m["away"]) or m["homeGoals"] is None:
                continue
            away = int(c==m["away"])
            diff = (m["homeGoals"]-m["awayGoals"])*(1-2*away)
            actual += 3 if diff>0 else int(diff==0)
            expected += baseline[:,i,away]
            path.append(dict(matchday=m["matchday"],points=actual,expectedPoints=round(expected.mean(),3)))
        performance[c] = dict(played=len(path),points=actual,expectedPoints=round(expected.mean(),3),
                              diff=round(actual-expected.mean(),3),tailProbability=round(np.mean(expected>=actual),6),
                              preseasonRank=pre_rank.index(c)+1,currentRank=now_rank.index(c)+1,byMatchday=path)
    return dict(season=season["season"],basedOnMatches=len(played),matchday=latest,modelVersion="dc-1",
                preseason=dict(reconstructed=True,cutoff=date.fromordinal(CUTOFF).isoformat(),teams=preseason),
                current=dict(teams=table),snapshots=snapshots,performance=performance,fixtures=fixtures,matchups=pairs)


def main() -> None:
    with publication_lock(DATA):
        season = read("season")
        cfg = Settings(**read("backtest")["settings"])
        result = forecast(read("history"),season,cfg)
        players,_ = project(read("players"),season,result["matchups"],result["current"]["teams"])
        changed = publish(DATA,dict(forecast=result,projections=players))
    print("Updated forecasts." if changed else "Forecasts unchanged.")


if __name__ == "__main__":
    main()
