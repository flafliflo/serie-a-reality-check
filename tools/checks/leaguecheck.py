import json,sys
sys.stdout.reconfigure(encoding='utf-8')
for l in (sys.argv[1:] or ['premier-league','bundesliga']):
    L=lambda n: json.load(open(f'data/{l}/{n}.json',encoding='utf-8'))
    s,p,f,v,b,pr=map(L,('season','players','forecast','validation','backtest','projections'))
    print('=====',l,v['totals'],len(v['warnings']),'Hinweise')
    T={t['id']:[0,0,0,0] for t in s['teams']}
    for m in s['matches']:
        if m['homeGoals'] is None: continue
        h,a=m['homeGoals'],m['awayGoals']
        for c,x,y in ((m['home'],h,a),(m['away'],a,h)):
            T[c][0]+=1; T[c][1]+=3*(x>y)+(x==y); T[c][2]+=x-y; T[c][3]+=x
    for c,t in sorted(T.items(),key=lambda x:(-x[1][1],-x[1][2],-x[1][3])):
        o=f['teams'][c] if 'teams' in f else {}
        k=v['clubs'][c]; print(c,t,{k[:6]:v for k,v in o.items() if not isinstance(v,(list,dict))},k)
    print({k:sum(1 for x in v['warnings'] if k in x) for k in ('differ','scorers unknown','no current table','not every goal','no complete table','missing','kept')})
    for x in v['warnings']:
        if 'differ' in x or 'unknown' in x or 'complete table' in x: print('  ',x[:170])
    print('last season known',sum(1 for x in p['players'] if x.get('lastSeason')),'of',len(p['players']),'unmatched',len(pr['unmatchedScorers']),[ (u.get('match') or u.get('matchId') or list(u.values())[0],u['player']) for u in pr['unmatchedScorers'][:25]])
    print('settings',b['settings'],{y:{m:round(q['logLoss'],4) for m,q in e['scores'].items()} for y,e in b['evaluation'].items()},{y:(e['dc']['pointsMAE'],e['baseline']['pointsMAE']) for y,e in b['preseason'].items()},b['playerCheck'])
