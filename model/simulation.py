"""Posterior predictive score matrices and complete round-robin simulations."""
import numpy as np
from numpy.polynomial.hermite import hermgauss
from scipy.special import gammaln
from .teams import Fit, SEED


def pair_matrix(f: Fit, h: np.ndarray, a: np.ndarray) -> np.ndarray:
    """Integrate the two correlated log rates using Gaussian quadrature."""
    n,p = f.n,f.p
    X = np.zeros((len(h),len(p)))
    Y = X.copy()
    r = np.arange(len(h))
    X[r,h], X[r,n+a], X[:,-3], X[:,-2] = 1,-1,1,1
    Y[r,a], Y[r,n+h], Y[:,-3] = 1,-1,1
    mx,my = X@p,Y@p
    vx = ((X@f.cov)*X).sum(1)+2*f.drift**2
    vy = ((Y@f.cov)*Y).sum(1)+2*f.drift**2
    xy = ((X@f.cov)*Y).sum(1)
    sx = np.sqrt(vx)
    slope = xy/sx
    sy = np.sqrt(np.maximum(vy-slope**2,0))
    nodes,weights = hermgauss(3)
    goals = np.arange(32)
    logfac = gammaln(goals+1)
    matrix = np.zeros((len(h),32,32))
    for i,wi in zip(nodes*np.sqrt(2),weights):
        for j,wj in zip(nodes*np.sqrt(2),weights):
            u,v = np.exp(mx+sx*i),np.exp(my+slope*i+sy*j)
            def poisson(rate):
                return np.exp(np.log(rate[:,None])*goals-rate[:,None]-logfac)
            part = poisson(u)[:,:,None]*poisson(v)[:,None,:]
            rho = feasible(p[-1],u,v)
            correction = part[:,1,1]*rho
            part[:,0,0] -= correction
            part[:,1,1] -= correction
            part[:,0,1] += correction
            part[:,1,0] += correction
            matrix += part*(wi*wj/np.pi)
    return matrix/matrix.sum((1,2))[:,None,None]


def feasible(rho: float | np.ndarray, u: np.ndarray, v: np.ndarray) -> np.ndarray:
    return np.clip(rho,-.999/np.maximum(u,v),np.minimum(.999,.999/(u*v)))


def outcomes(matrix: np.ndarray) -> np.ndarray:
    return np.stack([np.tril(matrix,-1).sum((1,2)),matrix.trace(axis1=1,axis2=2),
                     np.triu(matrix,1).sum((1,2))],axis=1)


def ranks(points: np.ndarray, direct_pts: np.ndarray, direct_gd: np.ndarray,
          gf: np.ndarray, ga: np.ndarray, lottery: np.ndarray) -> np.ndarray:
    tied = points[:,:,None] == points[:,None,:]
    mini_pts = (direct_pts*tied).sum(2)
    mini_gd = (direct_gd*tied).sum(2)
    order = np.lexsort((lottery,-gf,ga-gf,-mini_gd,-mini_pts,-points),axis=1)
    return np.argsort(order,axis=1)


def simulate(f: Fit, codes: list[str], teams: list[str], matches: list[dict],
             k: int, draws: int = 10000, seed: int = SEED,
             track: bool = False) -> tuple[dict,np.ndarray | None]:
    """k fixes results through that matchday. Every row is one joint season draw."""
    rng = np.random.default_rng(seed)
    n = len(teams)
    h,a = (np.array([teams.index(m[key]) for m in matches]) for key in ("home","away"))
    ids = np.array([codes.index(c) for c in teams])
    fixed = np.array([m["matchday"]<=k and m["homeGoals"] is not None for m in matches])
    hg,ag = (np.array([m[key] or 0 for m in matches]) for key in ("homeGoals","awayGoals"))
    future = ~fixed
    H,A = ids[h[future]],ids[a[future]]
    root = np.linalg.cholesky(f.cov)
    final_pts,final_ranks = [],[]
    tracked = [] if track else None
    for start in range(0,draws,500):
        size = min(500,draws-start)
        p = f.p+rng.standard_normal((size,len(f.p)))@root.T
        p[:,:2*f.n] += rng.normal(0,f.drift,(size,2*f.n))
        u = np.exp(p[:,[-3]]+p[:,[-2]]+p[:,H]-p[:,f.n+A])
        v = np.exp(p[:,[-3]]+p[:,A]-p[:,f.n+H])
        x,y = rng.poisson(u),rng.poisson(v)
        # Transport exactly the four low-cell probability masses.
        rho = feasible(p[:,[-1]],u,v)
        q = rng.random(u.shape)
        plus = ((x==0)&(y==0)&(q<rho*u*v)) | ((x==1)&(y==0)&(q< -rho*v))
        minus = ((x==1)&(y==1)&(q<rho)) | ((x==0)&(y==1)&(q< -rho*u))
        y += plus.astype(int)-minus.astype(int)
        home,away = np.broadcast_to(hg,(size,len(h))).copy(),np.broadcast_to(ag,(size,len(h))).copy()
        home[:,future],away[:,future] = x,y
        hp = 3*(home>away)+(home==away)
        ap = 3*(home<away)+(home==away)
        if track:
            tracked.append(np.stack([hp,ap],axis=2).astype(np.int8))
        def directed(values):
            table = np.zeros((size,n,n),dtype=np.int16)
            table[:,h,a] = values
            return table
        dp = directed(hp)+directed(ap).transpose(0,2,1)
        goals = directed(home)+directed(away).transpose(0,2,1)
        diff = goals-goals.transpose(0,2,1)
        points = dp.sum(2)
        final_pts.append(points)
        final_ranks.append(ranks(points,dp,diff,goals.sum(2),goals.sum(1),rng.random((size,n))))
    points,rank = np.concatenate(final_pts),np.concatenate(final_ranks)
    result = {}
    for i,c in enumerate(teams):
        pos = np.bincount(rank[:,i],minlength=n)/draws
        lo,med,hi = np.quantile(points[:,i],[.1,.5,.9],method="nearest")
        result[c] = dict(expPoints=round(points[:,i].mean(),3),p10=int(lo),p50=int(med),p90=int(hi),
                         expRank=round(rank[:,i].mean()+1,4),positions=pos.round(6).tolist(),
                         title=float(pos[0]),top4=round(pos[:4].sum(),6),relegation=round(pos[-3:].sum(),6),
                         attack=round(f.p[ids[i]],5),defence=round(f.p[f.n+ids[i]],5),
                         defenceRateCV=round(np.sqrt(np.expm1(f.cov[f.n+ids[i],f.n+ids[i]]+f.drift**2)),6))
    return result,np.concatenate(tracked) if track else None
