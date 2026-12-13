# Re-implements Cl06Group::build from v9.rs exactly and checks closure.
FANO=[[1,2,3],[1,4,5],[1,7,6],[2,4,6],[2,5,7],[3,4,7],[3,6,5]]
def ob(i,j):
    if i==0: return (1,j)
    if j==0: return (1,i)
    if i==j: return (-1,0)
    for a,b,c in FANO:
        if i==a and j==b: return (1,c)
        if i==b and j==c: return (1,a)
        if i==c and j==a: return (1,b)
        if i==b and j==a: return (-1,c)
        if i==c and j==b: return (-1,a)
        if i==a and j==c: return (-1,b)
    return (1,0)
gp=[];gs=[]
for g in range(16):
    k=g&7; s0=1 if g<8 else -1
    p=[];s=[]
    for j in range(8):
        sg,idx=ob(k,j); p.append(idx); s.append(s0*sg)
    gp.append(tuple(p)); gs.append(tuple(s))
def comp(pa,sa,pb,sb):
    po=[];so=[]
    for j in range(8):
        m=pb[j]; po.append(pa[m]); so.append(sa[m]*sb[j])
    return tuple(po),tuple(so)
frames=[(gp[0],gs[0])]
for g in range(1,16):
    if (gp[g],gs[g]) not in frames and len(frames)<64: frames.append((gp[g],gs[g]))
head=0
while len(frames)<64 and head<len(frames):
    bp,bs=frames[head]
    for g in range(1,8):
        n=comp(gp[g],gs[g],bp,bs)
        if n not in frames and len(frames)<64: frames.append(n)
    head+=1
print("frames",len(frames))
# Full closure without the 64 cap
full=list(frames); i=0
while i<len(full):
    for g in range(1,16):
        n=comp(gp[g],gs[g],*full[i])
        if n not in full: full.append(n)
    i+=1
print("true generated group order",len(full))
S=set(frames); miss=0; fb=0
for a in frames:
    for b in frames:
        c=comp(*a,*b)
        if c not in S: miss+=1
print("compose pairs outside the 64-set (fallback used):",miss,"of",64*64)
# are generators closed? is the identity frame 0?
print("frame0 is identity:", frames[0]==(tuple(range(8)),(1,)*8))
# inverse check
invmiss=0
for a in frames:
    p,s=a; ip=[0]*8; is_=[1]*8
    for j in range(8): ip[p[j]]=j; is_[p[j]]=s[j]
    if (tuple(ip),tuple(is_)) not in S: invmiss+=1
print("frames whose inverse is outside the set:",invmiss)
# is the L_e generated set even subgroup? count odd elements in first 64
# Build compose table with the Rust fallback rule and test group laws
idx={f:i for i,f in enumerate(frames)}
C=[[0]*64 for _ in range(64)]
for a in range(64):
    for b in range(64):
        cp,cs=comp(*frames[a],*frames[b])
        if (cp,cs) in idx: C[a][b]=idx[(cp,cs)]
        else:
            best=0;bs=-99
            for c in range(64):
                sc=0
                for j in range(8):
                    if frames[c][0][j]==cp[j]: sc+= 2 if frames[c][1][j]==cs[j] else 1
                if sc>bs: bs=sc;best=c
            C[a][b]=best
assoc_fail=sum(1 for a in range(64) for b in range(64) for c in range(64) if C[C[a][b]][c]!=C[a][C[b][c]])
print("associativity failures:",assoc_fail,"of",64**3)
noncomm=sum(1 for a in range(64) for b in range(64) if C[a][b]!=C[b][a])
print("non-commuting ordered pairs in table:",noncomm)
# latin square? (group tables are latin squares)
rows_ok=sum(1 for a in range(64) if len(set(C[a]))==64)
print("rows that are permutations (latin):",rows_ok,"/64")
# the true closed 64-subgroup option: even elements = products of even number of generators
# compute parity by BFS distance in generated group
from collections import deque
gens=[(gp[g],gs[g]) for g in range(1,8)]
par={full[0]:0}; dq=deque([full[0]])
while dq:
    x=dq.popleft()
    for g in gens:
        n=comp(*g,*x)
        if n not in par: par[n]=1-par[x]; dq.append(n)
print("even elements in full group:",sum(1 for v in par.values() if v==0))
print("parity mix in the 64-set: even",sum(1 for f in frames if par[f]==0),"odd",sum(1 for f in frames if par[f]==1))
