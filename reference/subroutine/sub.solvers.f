*  Written for bodywave in place of the Numerical Recipes and Lawson-Hanson
*  routines the 2003 programs called. src/inversion/linalg.rs computes
*  spdinv and symeig3, and src/slip/nnls.rs computes fnnls, with the same
*  operations in the same order, so both give the same bits.
*
      subroutine spdinv(a,n,np,b,info)
*  The inverse b of the symmetric positive definite matrix a, by Cholesky
*  factorisation in double precision. Only the lower triangle of a is
*  read. info is the column of the first pivot that is not positive, and
*  0 on success.
      integer n,np,info,nmax,i,j,k,col
      parameter (nmax=100)
      real a(np,np),b(np,np)
      double precision l(nmax,nmax),x(nmax),s
      if(n.gt.nmax) stop 'spdinv: matrix larger than nmax'
      info=0
      do j=1,n
        s=dble(a(j,j))
        do k=1,j-1
          s=s-l(j,k)*l(j,k)
        enddo
        if(s.le.0d0) then
          info=j
          return
        endif
        l(j,j)=sqrt(s)
        do i=j+1,n
          s=dble(a(i,j))
          do k=1,j-1
            s=s-l(i,k)*l(j,k)
          enddo
          l(i,j)=s/l(j,j)
        enddo
      enddo
      do col=1,n
        do i=1,n
          s=0d0
          if(i.eq.col) s=1d0
          do k=1,i-1
            s=s-l(i,k)*x(k)
          enddo
          x(i)=s/l(i,i)
        enddo
        do i=n,1,-1
          s=x(i)
          do k=i+1,n
            s=s-l(k,i)*x(k)
          enddo
          x(i)=s/l(i,i)
        enddo
        do i=1,n
          b(i,col)=real(x(i))
        enddo
      enddo
      end

      subroutine symeig3(a,e,v,info)
*  Eigenvalues e, in descending order, and eigenvectors v (as columns) of
*  the symmetric 3 by 3 matrix a, by cyclic Jacobi rotations in double
*  precision. info is 1 when 50 sweeps leave the off-diagonal above
*  1e-15 of the matrix norm, and 0 otherwise.
      integer info,i,j,k,p,q,sweep,m
      real a(3,3),e(3),v(3,3)
      double precision w(3,3),u(3,3),frob,off,tau,t,c,s,wp,wq
      frob=0d0
      do j=1,3
        do i=1,3
          w(i,j)=dble(a(i,j))
          u(i,j)=0d0
          frob=frob+w(i,j)*w(i,j)
        enddo
        u(j,j)=1d0
      enddo
      info=1
      do sweep=1,50
        off=w(1,2)*w(1,2)+w(1,3)*w(1,3)+w(2,3)*w(2,3)
        if(off.le.1d-30*frob) then
          info=0
          goto 10
        endif
        do p=1,2
          do q=p+1,3
            if(w(p,q).ne.0d0) then
              tau=(w(q,q)-w(p,p))/(2d0*w(p,q))
              t=1d0/(abs(tau)+sqrt(1d0+tau*tau))
              if(tau.lt.0d0) t=-t
              c=1d0/sqrt(1d0+t*t)
              s=t*c
              do k=1,3
                wp=w(k,p)
                wq=w(k,q)
                w(k,p)=c*wp-s*wq
                w(k,q)=s*wp+c*wq
              enddo
              do k=1,3
                wp=w(p,k)
                wq=w(q,k)
                w(p,k)=c*wp-s*wq
                w(q,k)=s*wp+c*wq
              enddo
              w(p,q)=0d0
              w(q,p)=0d0
              do k=1,3
                wp=u(k,p)
                wq=u(k,q)
                u(k,p)=c*wp-s*wq
                u(k,q)=s*wp+c*wq
              enddo
            endif
          enddo
        enddo
      enddo
*  Selection sort, largest first; a tie keeps the earlier column.
10    do i=1,2
        m=i
        do j=i+1,3
          if(w(j,j).gt.w(m,m)) m=j
        enddo
        if(m.ne.i) then
          wp=w(i,i)
          w(i,i)=w(m,m)
          w(m,m)=wp
          do k=1,3
            wp=u(k,i)
            u(k,i)=u(k,m)
            u(k,m)=wp
          enddo
        endif
      enddo
      do j=1,3
        e(j)=real(w(j,j))
        do i=1,3
          v(i,j)=real(u(i,j))
        enddo
      enddo
      end

      subroutine fnnls(a,mda,m,n,b,x,rnorm,info)
*  The nonnegative least-squares solution x of a x = b, a being m by n
*  in an array with leading dimension mda. Active-set method of Lawson
*  and Hanson (1974, ch. 23), run on the normal equations in double
*  precision as in Bro and de Jong (1997, J. Chemometrics 11, 393). A
*  column whose coefficient is not positive when it enters is set aside
*  until another column enters; that keeps the method from cycling.
*  rnorm is the norm of b - a x. info is 1 when 3n inner iterations do
*  not converge, 2 when a factorisation fails, and 0 otherwise.
      integer mda,m,n,info,nmax,i,j,k,jmax,jmin,iter,fail
      parameter (nmax=2000)
      real a(mda,n),b(m),x(n),rnorm
      double precision ata(nmax,nmax),atb(nmax),xd(nmax),s(nmax),
     &  w(nmax),sum,anorm,tol,wmax,alpha,t
      logical pas(nmax),skip(nmax)
      if(n.gt.nmax) stop 'fnnls: more unknowns than nmax'
      do j=1,n
        do i=1,j
          sum=0d0
          do k=1,m
            sum=sum+dble(a(k,i))*dble(a(k,j))
          enddo
          ata(i,j)=sum
          ata(j,i)=sum
        enddo
        sum=0d0
        do k=1,m
          sum=sum+dble(a(k,j))*dble(b(k))
        enddo
        atb(j)=sum
      enddo
*  The gradient test is relative to the 1-norm of the normal matrix.
      anorm=0d0
      do j=1,n
        sum=0d0
        do i=1,n
          sum=sum+abs(ata(i,j))
        enddo
        anorm=max(anorm,sum)
      enddo
      tol=10d0*epsilon(1d0)*anorm*dble(n)
      do j=1,n
        xd(j)=0d0
        pas(j)=.false.
        skip(j)=.false.
      enddo
      info=0
      iter=0
*  w is the negative gradient of the squared residual over two.
10    do i=1,n
        sum=atb(i)
        do j=1,n
          sum=sum-ata(i,j)*xd(j)
        enddo
        w(i)=sum
      enddo
20    jmax=0
      wmax=tol
      do j=1,n
        if(.not.pas(j).and..not.skip(j).and.w(j).gt.wmax) then
          jmax=j
          wmax=w(j)
        endif
      enddo
      if(jmax.eq.0) goto 90
      pas(jmax)=.true.
      call fnnlsp(ata,atb,n,pas,s,fail)
      if(fail.ne.0.or.s(jmax).le.0d0) then
        pas(jmax)=.false.
        skip(jmax)=.true.
        goto 20
      endif
      do j=1,n
        skip(j)=.false.
      enddo
*  Step from xd towards s until the first passive coefficient reaches
*  zero, drop it, and solve again, until s is positive on the passive
*  set. Every passive xd is positive here, so xd - s > 0 below.
30    jmin=0
      alpha=0d0
      do j=1,n
        if(pas(j).and.s(j).le.0d0) then
          t=xd(j)/(xd(j)-s(j))
          if(jmin.eq.0.or.t.lt.alpha) then
            jmin=j
            alpha=t
          endif
        endif
      enddo
      if(jmin.eq.0) then
        do j=1,n
          xd(j)=s(j)
        enddo
        goto 10
      endif
      iter=iter+1
      if(iter.gt.3*n) then
        info=1
        goto 90
      endif
      do j=1,n
        if(pas(j)) then
          xd(j)=xd(j)+alpha*(s(j)-xd(j))
          if(j.eq.jmin.or.xd(j).le.0d0) then
            xd(j)=0d0
            pas(j)=.false.
          endif
        endif
      enddo
      call fnnlsp(ata,atb,n,pas,s,fail)
      if(fail.ne.0) then
        info=2
        goto 90
      endif
      goto 30
90    do j=1,n
        x(j)=real(xd(j))
      enddo
      sum=0d0
      do k=1,m
        t=dble(b(k))
        do j=1,n
          t=t-dble(a(k,j))*dble(x(j))
        enddo
        sum=sum+t*t
      enddo
      rnorm=real(sqrt(sum))
      end

      subroutine fnnlsp(ata,atb,n,pas,s,fail)
*  The least-squares coefficients s of the passive columns, by Cholesky
*  factorisation of their block of the normal matrix ata; s is zero on
*  the other columns. fail is 1 when a pivot is not positive.
      integer n,fail,nmax,np,i,j,k,idx(2000)
      parameter (nmax=2000)
      double precision ata(nmax,nmax),atb(nmax),s(nmax),
     &  l(nmax,nmax),y(nmax),sum
      logical pas(nmax)
      np=0
      do j=1,n
        s(j)=0d0
        if(pas(j)) then
          np=np+1
          idx(np)=j
        endif
      enddo
      fail=0
      do j=1,np
        sum=ata(idx(j),idx(j))
        do k=1,j-1
          sum=sum-l(j,k)*l(j,k)
        enddo
        if(sum.le.0d0) then
          fail=1
          return
        endif
        l(j,j)=sqrt(sum)
        do i=j+1,np
          sum=ata(idx(i),idx(j))
          do k=1,j-1
            sum=sum-l(i,k)*l(j,k)
          enddo
          l(i,j)=sum/l(j,j)
        enddo
      enddo
      do i=1,np
        sum=atb(idx(i))
        do k=1,i-1
          sum=sum-l(i,k)*y(k)
        enddo
        y(i)=sum/l(i,i)
      enddo
      do i=np,1,-1
        sum=y(i)
        do k=i+1,np
          sum=sum-l(k,i)*y(k)
        enddo
        y(i)=sum/l(i,i)
      enddo
      do i=1,np
        s(idx(i))=y(i)
      enddo
      end
