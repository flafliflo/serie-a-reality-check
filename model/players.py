"""Empirical-Bayes scoring rates per appearance and player forecast check."""
from collections import defaultdict
import numpy as np
from scipy.optimize import minimize_scalar
from scipy.special import gammaln, xlogy
from scipy.stats import gamma, nbinom
from pipeline.players import key, plain

B_FACTOR = .70


def priors(data: dict) -> dict:
    current = {p["id"].partition(":")[2].replace("_"," "): p["position"] for p in data["players"] if p["position"]}
    pooled = defaultdict(lambda: [0,0,None])
    for page in data["priorPages"].values():
        if page["competition"] != "Serie A":
            continue
        for row in page["rows"]:
            if not row["apps"]:
                continue
            total = pooled[row["target"]]
            total[0] += row["goals"]
            total[1] += row["apps"]
            total[2] = row["position"] or total[2] or current.get(row["target"])
    groups = defaultdict(list)
    for goals,apps,pos in pooled.values():
        if pos != "GK":
            groups["outfield"].append((goals,apps))
            if pos:
                groups[pos].append((goals,apps))
    result = {}
    for pos,rows in groups.items():
        g,a = np.array(rows).T
        mean = g.sum()/a.sum()
        def loss(log_strength):
            beta = np.exp(log_strength)
            shape = beta*mean
            return -np.sum(gammaln(g+shape)-gammaln(shape)+shape*np.log(beta/(beta+a))
                           + g*np.log(a/(beta+a)))
        opt = minimize_scalar(loss,bounds=(np.log(.1),np.log(10000)),method="bounded")
        result[pos] = dict(mean=float(mean),strength=float(np.exp(opt.x)),players=len(g))
    return result


def chance(rate: float, shape: float, matchup: float, team_mean: float) -> float:
    return float(-np.expm1(-shape*np.log1p(rate*matchup/(team_mean*shape))))


def confidence(apps: int, cv: float) -> str:
    if apps >= 12 and cv <= .35:
        return "high"
    if apps >= 5 and cv <= .70:
        return "medium"
    return "low"


def project(data: dict, season: dict, pairs: dict, teams: dict | None = None) -> tuple[dict,dict]:
    groups = priors(data)
    lookup = defaultdict(set)
    means = {t:np.mean([pairs[t][o]["expHome"] for o in pairs[t]]+
                       [pairs[o][t]["expAway"] for o in pairs[t]]) for t in pairs}
    players,counts = {},defaultdict(lambda:defaultdict(int))
    errors = []
    dev = []
    for p in data["players"]:
        pid,t = p["id"],p["teamId"]
        for alias in [pid.partition(":")[2].replace("_"," "),p["name"],p.get("squadTarget",p["name"])]:
            lookup[t,key(alias)].add(pid)
        if p["apps"] is None or p["goals"] is None:
            players[pid] = dict(unavailable="Missing or ambiguous league statistics")
            continue
        if p["position"] == "GK":
            cv = teams[t]["defenceRateCV"] if teams else float("inf")
            players[pid] = dict(basis="goalkeeper",teamId=t,
                                confidence=confidence(p["apps"],cv))
            continue
        pos = p["position"] if p["position"] in groups else "outfield"
        mean,beta = groups[pos]["mean"],groups[pos]["strength"]
        shape = mean*beta
        last = p["lastSeason"]
        if last:
            beta += last["apps"]
            shape += last["goals"]*(B_FACTOR if last["competition"]=="Serie B" else 1.)
        pre = shape/beta
        apps,g = p["apps"],p["goals"]
        expected = pre*apps
        tail = float(nbinom.sf(g-1,shape,beta/(beta+apps))) if apps else float(g==0)
        shape += g
        beta += apps
        rate = shape/beta
        lo,hi = gamma.ppf([.1,.9],shape,scale=1/beta)
        cv = 1/np.sqrt(shape)
        players[pid] = dict(preseasonRate=round(pre,7),currentRate=round(rate,7),rateLow=round(lo,7),
                            rateHigh=round(hi,7),shape=round(shape,7),expectedGoals=round(expected,4),
                            diff=round(g-expected,4),tailProbability=round(tail,7),confidence=confidence(apps,cv),
                            basis=pos,teamMeanLambda=round(means[t],7))
        if apps:
            def deviance(m):
                return 2*(xlogy(g,g/m)-g+m)
            dev.append((deviance(expected),deviance(mean*apps)))
    for m in season["matches"]:
        for side,events in (m["scorers"] or {}).items():
            t,opp = m[side],m["away" if side=="home" else "home"]
            for e in events:
                if e["kind"]=="ownGoal":
                    continue
                name = e["player"]
                found = lookup[t,key(name)] or lookup[t,key(plain(name))]
                if len(found)==1:
                    pid, = found
                    counts[pid][opp] += 1
                else:
                    errors.append(dict(match=m["id"],team=t,player=name,minute=e["minute"]))
    player_dev,base_dev = np.mean(dev,axis=0)
    return (dict(players=players,headToHead=counts,unmatchedScorers=errors,positionPriors=groups),
            dict(players=len(dev),preseasonPoissonDeviance=round(player_dev,5),
                 positionAveragePoissonDeviance=round(base_dev,5),preseasonBetter=bool(player_dev<base_dev)))
