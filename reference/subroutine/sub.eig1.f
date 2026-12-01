      subroutine eig1(a,k,n,mode,e,dummy,u,wk,icon)
*  This replaces "EIG1" included in FACOM SSLII (subroutine package).
*  "mode" & "dummy" are used just for the consistency of the arguments.
*  Only the 3 by 3 case is used, by sub.dcp.f.
      real a(k,n),u(k,n),e(n),dummy(n),wk(n)
      if(k.ne.3.or.n.ne.3) stop 'eig1: only 3 by 3'
      call symeig3(a,e,u,icon)
      end
