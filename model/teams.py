"""Time-weighted, penalised Dixon–Coles likelihood and Laplace covariance."""
from dataclasses import dataclass
from datetime import date
import numpy as np
from scipy.optimize import minimize
from scipy.sparse import csr_matrix

SEED = 271828
CUTOFF = date(2026, 8, 22).toordinal()


@dataclass(frozen=True)
class Settings:
    halfLife: int
    shrinkage: float
    drift: float


@dataclass
class Games:
    codes: list[str]
    day: np.ndarray
    season: np.ndarray
    h: np.ndarray
    a: np.ndarray
    x: np.ndarray
    y: np.ndarray

    @classmethod
    def read(cls, history: dict, season: dict) -> "Games":
        rows = [(d, int(s["season"][:4]), h, a, x, y) for s in history["seasons"]
                if s["competition"] == "Serie A" for d, _, h, a, x, y in s["results"]]
        rows += [(m["date"], 2026, m["home"], m["away"], m["homeGoals"], m["awayGoals"])
                 for m in season["matches"] if m["homeGoals"] is not None]
        codes = sorted({r[j] for r in rows for j in (2, 3)} | {t["id"] for t in season["teams"]})
        numeric = [(date.fromisoformat(d).toordinal(), s, codes.index(h), codes.index(a), x, y)
                   for d, s, h, a, x, y in sorted(rows)]
        return cls(codes, *np.array(numeric, dtype=int).T)

    def priors(self, year: int, entrants: np.ndarray, strength: float) -> tuple:
        n = len(self.codes)
        mu = np.zeros(2*n+3)
        prec = np.full(2*n+3, float(strength))
        prec[-3:] = [.05, .1, 12.]
        previous = set()
        gf = ga = matches = league_goals = league_games = 0
        for s in sorted(set(self.season[self.season < year])):
            mask = self.season == s
            h, a, x, y = (v[mask] for v in (self.h,self.a,self.x,self.y))
            clubs = set(h) | set(a)
            if previous:
                promoted = list(clubs - previous)
                ph, pa = np.isin(h, promoted), np.isin(a, promoted)
                gf += x[ph].sum() + y[pa].sum()
                ga += y[ph].sum() + x[pa].sum()
                matches += ph.sum() + pa.sum()
                league_goals += x.sum() + y.sum()
                league_games += 2*len(x)
            previous = clubs
        new = np.array(sorted(set(entrants) - previous), dtype=int)
        rate = league_goals/max(1,league_games)
        if matches and rate:
            mu[new] = np.log((gf+rate)/(matches+1)/rate)
            mu[n+new] = -np.log((ga+rate)/(matches+1)/rate)
        prec[new] *= .5
        prec[n+new] *= .5
        return mu, prec


class Likelihood:
    def __init__(self, games: Games, mask: np.ndarray, asof: int, cfg: Settings, prior: tuple):
        self.n = len(games.codes)
        self.h,self.a,self.x,self.y = (v[mask] for v in (games.h,games.a,games.x,games.y))
        self.w = np.exp2((games.day[mask]-asof)/cfg.halfLife)
        self.mu,self.prec = prior
        self.low = (self.x < 2) & (self.y < 2)

    def terms(self, p: np.ndarray) -> tuple:
        n,h,a,x,y = self.n,self.h,self.a,self.x,self.y
        lh = p[-3]+p[-2]+p[h]-p[n+a]
        la = p[-3]+p[a]-p[n+h]
        u,v = np.exp(lh),np.exp(la)
        # In a low cell tau = 1 + rho*z. z has log-rate exponents A and B.
        A,B = (x==0) & self.low,(y==0) & self.low
        z = np.where(self.low, np.where(x==y,-1.,1.)*np.where(A,u,1)*np.where(B,v,1),0.)
        return lh,la,u,v,A,B,z,1+p[-1]*z

    def objective(self, p: np.ndarray) -> tuple[float,np.ndarray]:
        lh,la,u,v,A,B,z,tau = self.terms(p)
        # Smooth quadratic continuation below the feasible boundary for line search.
        safe = np.maximum(tau,1e-5)
        gap = (tau-safe)/safe
        logtau = np.log(safe)+gap-.5*gap**2
        inverse = (1-gap)/safe
        delta = p-self.mu
        loss = self.w @ (u+v-self.x*lh-self.y*la-logtau) + .5*(delta*self.prec)@delta
        corr = self.w*z*inverse
        dh = self.w*(u-self.x)-corr*p[-1]*A
        da = self.w*(v-self.y)-corr*p[-1]*B
        count = lambda i,w: np.bincount(i,weights=w,minlength=self.n)
        grad = np.r_[count(self.h,dh)+count(self.a,da), -count(self.a,dh)-count(self.h,da),
                     dh.sum()+da.sum(),dh.sum(),-corr.sum()]
        return float(loss),grad+self.prec*delta

    def hessian(self,p: np.ndarray) -> np.ndarray:
        _,_,u,v,A,B,z,tau = self.terms(p)
        n,k = self.n,len(p)
        def design(first, second, home):
            idx = np.column_stack((first,n+second,np.full(len(first),k-3),np.full(len(first),k-2)))
            vals = np.tile([1.,-1.,1.,float(home)],len(first))
            return csr_matrix((vals,idx.ravel(),np.arange(0,4*len(first)+1,4)),shape=(len(first),k))
        X,Y = design(self.h,self.a,True),design(self.a,self.h,False)
        Z = X.multiply(A[:,None])+Y.multiply(B[:,None])
        def gram(mat,w):
            return (mat.T @ mat.multiply(w[:,None])).toarray()
        c = self.w*z/tau**2
        H = np.diag(self.prec)+gram(X,self.w*u)+gram(Y,self.w*v)-gram(Z,c*p[-1])
        cross = np.asarray(Z.T@c).ravel()
        H[-1,:] -= cross
        H[:,-1] -= cross
        H[-1,-1] += self.w @ (z/tau)**2
        return H


@dataclass
class Fit:
    p: np.ndarray
    cov: np.ndarray
    n: int
    drift: float


def fit(g: Games, mask: np.ndarray, asof: int, cfg: Settings, prior: tuple,
        warm: np.ndarray | None = None, covariance: bool = True) -> Fit:
    problem = Likelihood(g,mask,asof,cfg,prior)
    n = len(g.codes)
    initial = prior[0].copy() if warm is None else warm
    result = minimize(problem.objective,initial,jac=True,method="L-BFGS-B",
                      bounds=[(-2.,2.)]*(2*n)+[(-1.,1.2),(-1.,1.),(-.18,.10)],
                      options=dict(ftol=1e-10,gtol=1e-5,maxiter=180))
    if not result.success:
        raise ValueError(f"Dixon-Coles fit failed: {result.message}")
    cov = np.empty((0,0))
    if covariance:
        val,vec = np.linalg.eigh(problem.hessian(result.x))
        cov = (vec/np.maximum(val,1e-5))@vec.T
    return Fit(result.x,cov,n,cfg.drift)
