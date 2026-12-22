from copy import deepcopy
from itertools import permutations
import numpy as np
import pytest
from scipy.optimize._numdiff import approx_derivative

from model.build import forecast
from model.players import chance, project
from model.simulation import ranks
from model.teams import Games, Likelihood, Settings, fit


def synthetic():
    rng = np.random.default_rng(803)
    n = 4
    h,a = np.tile(list(permutations(range(n),2)),(150,1)).T
    attack = np.array([-.4,-.12,.12,.4])
    defence = np.array([.2,-.3,.3,-.2])
    x = rng.poisson(np.exp(.25+attack[h]-defence[a]))
    y = rng.poisson(np.exp(.05+attack[a]-defence[h]))
    return Games(list("ABCD"),np.arange(len(h)),np.full(len(h),2024),h,a,x,y),attack,defence


def test_likelihood_derivatives_and_recovery():
    g,att,defence = synthetic()
    cfg = Settings(100000,4,.1)
    sel = g.day>=0
    prior = g.priors(2025,np.arange(4),cfg.shrinkage)
    likelihood = Likelihood(g,sel,1800,cfg,prior)
    p = np.linspace(-.1,.1,11)
    p[-1] = -.06
    analytic = likelihood.objective(p)[1]
    numeric = approx_derivative(lambda x:likelihood.objective(x)[0],p)
    np.testing.assert_allclose(analytic,numeric.ravel(),atol=1e-6)
    np.testing.assert_allclose(likelihood.hessian(p),approx_derivative(lambda x:likelihood.objective(x)[1],p),atol=1e-5)
    f = fit(g,sel,1800,cfg,prior)
    np.testing.assert_allclose(f.p[:4],att,atol=.12)
    np.testing.assert_allclose(f.p[4:8],defence,atol=.12)
    assert np.linalg.eigvalsh(f.cov).min()>0


def test_tied_mini_table_before_overall_difference():
    # A and B drew on head-to-head points. B won the two-leg aggregate.
    dp = np.array([[[0,3,6],[3,0,6],[0,0,0]]])
    dg = np.array([[[0,-1,9],[1,0,1],[-9,-1,0]]])
    got = ranks(dp.sum(2),dp,dg,np.array([[20,15,2]]),np.array([[8,10,19]]),np.zeros((1,3)))
    assert got.tolist()==[[1,0,2]]


def test_snapshot_cutoffs_and_probability_mass():
    codes = list("ABCDE")
    rows,matches = [],[]
    for i,(h,a) in enumerate(permutations(codes,2)):
        rows.append(["2025-10-01","Matchday 1",h,a,i%3,(i//2)%3])
        k = 1+i//5
        matches.append(dict(id=h+"-"+a,home=h,away=a,date=f"2026-09-0{k}",matchday=k,
                            homeGoals=i%3 if k<=2 else None,awayGoals=0 if k<=2 else None))
    season = dict(season="2026-27",teams=[{"id":c} for c in codes],matches=matches)
    history = dict(seasons=[dict(season="2025-26",competition="Serie A",results=rows)])
    def run(s):
        return forecast(history,s,Settings(250,12,.09),draws=200)
    original = run(season)
    assert original==run(season)
    changed = deepcopy(season)
    changed["matches"][6]["homeGoals"] = 8
    other = run(changed)
    assert other["preseason"]==original["preseason"]
    assert other["snapshots"][0]==original["snapshots"][0]
    assert other["current"]!=original["current"]
    for block in ("preseason","current"):
        tables = list(original[block]["teams"].values())
        pos = np.array([t["positions"] for t in tables])
        np.testing.assert_allclose(pos.sum(0),1)
        np.testing.assert_allclose(pos.sum(1),1)
        for key,total in (("title",1),("top4",4),("relegation",3)):
            assert sum(t[key] for t in tables)==pytest.approx(total)
    assert all(m["pHome"]+m["pDraw"]+m["pAway"]==pytest.approx(1,abs=2e-7) for m in original["fixtures"])


def test_shrinkage_and_client_example():
    rows = [dict(target=str(i),position="FW",apps=20,goals=g) for i,g in enumerate([1,2,4,6])]
    player = dict(id="A:Alice",teamId="A",name="Alice",position="FW",apps=1,goals=1,lastSeason=None)
    data = dict(priorPages={"A":dict(competition="Serie A",rows=rows)},players=[player])
    neutral = {"expHome":1.5,"expAway":1.1}
    doc,_ = project(data,{"matches":[]},{"A":{"B":neutral},"B":{"A":neutral}})
    assert 0<doc["players"]["A:Alice"]["currentRate"]<.5
    assert chance(.2,4.,1.8,1.5)==pytest.approx(.2079063368)
