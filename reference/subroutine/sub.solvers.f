*  Written for bodywave in place of the Numerical Recipes routines the
*  2003 programs called. src/inversion/linalg.rs computes the same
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
