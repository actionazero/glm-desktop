function By(o) {
  return o && o.__esModule && Object.prototype.hasOwnProperty.call(o, "default") ? o.default : o;
}
var dr = { exports: {} }, Zi = {};
/**
 * @license React
 * react-jsx-runtime.production.js
 *
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This source code is licensed under the MIT license found in the
 * LICENSE file in the root directory of this source tree.
 */
var lg;
function Ly() {
  if (lg) return Zi;
  lg = 1;
  var o = Symbol.for("react.transitional.element"), h = Symbol.for("react.fragment");
  function s(u, d, m) {
    var g = null;
    if (m !== void 0 && (g = "" + m), d.key !== void 0 && (g = "" + d.key), "key" in d) {
      m = {};
      for (var _ in d)
        _ !== "key" && (m[_] = d[_]);
    } else m = d;
    return d = m.ref, {
      $$typeof: o,
      type: u,
      key: g,
      ref: d !== void 0 ? d : null,
      props: m
    };
  }
  return Zi.Fragment = h, Zi.jsx = s, Zi.jsxs = s, Zi;
}
var ag;
function Gy() {
  return ag || (ag = 1, dr.exports = Ly()), dr.exports;
}
var f = Gy(), hr = { exports: {} }, Ki = {}, mr = { exports: {} }, gr = {};
/**
 * @license React
 * scheduler.production.js
 *
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This source code is licensed under the MIT license found in the
 * LICENSE file in the root directory of this source tree.
 */
var ng;
function Yy() {
  return ng || (ng = 1, (function(o) {
    function h(Y, I) {
      var P = Y.length;
      Y.push(I);
      t: for (; 0 < P; ) {
        var yt = P - 1 >>> 1, mt = Y[yt];
        if (0 < d(mt, I))
          Y[yt] = I, Y[P] = mt, P = yt;
        else break t;
      }
    }
    function s(Y) {
      return Y.length === 0 ? null : Y[0];
    }
    function u(Y) {
      if (Y.length === 0) return null;
      var I = Y[0], P = Y.pop();
      if (P !== I) {
        Y[0] = P;
        t: for (var yt = 0, mt = Y.length, ue = mt >>> 1; yt < ue; ) {
          var _e = 2 * (yt + 1) - 1, Ol = Y[_e], S = _e + 1, G = Y[S];
          if (0 > d(Ol, P))
            S < mt && 0 > d(G, Ol) ? (Y[yt] = G, Y[S] = P, yt = S) : (Y[yt] = Ol, Y[_e] = P, yt = _e);
          else if (S < mt && 0 > d(G, P))
            Y[yt] = G, Y[S] = P, yt = S;
          else break t;
        }
      }
      return I;
    }
    function d(Y, I) {
      var P = Y.sortIndex - I.sortIndex;
      return P !== 0 ? P : Y.id - I.id;
    }
    if (o.unstable_now = void 0, typeof performance == "object" && typeof performance.now == "function") {
      var m = performance;
      o.unstable_now = function() {
        return m.now();
      };
    } else {
      var g = Date, _ = g.now();
      o.unstable_now = function() {
        return g.now() - _;
      };
    }
    var T = [], R = [], N = 1, p = null, A = 3, L = !1, B = !1, q = !1, U = !1, J = typeof setTimeout == "function" ? setTimeout : null, j = typeof clearTimeout == "function" ? clearTimeout : null, F = typeof setImmediate < "u" ? setImmediate : null;
    function D(Y) {
      for (var I = s(R); I !== null; ) {
        if (I.callback === null) u(R);
        else if (I.startTime <= Y)
          u(R), I.sortIndex = I.expirationTime, h(T, I);
        else break;
        I = s(R);
      }
    }
    function V(Y) {
      if (q = !1, D(Y), !B)
        if (s(T) !== null)
          B = !0, it || (it = !0, ct());
        else {
          var I = s(R);
          I !== null && $(V, I.startTime - Y);
        }
    }
    var it = !1, Z = -1, at = 5, Mt = -1;
    function ft() {
      return U ? !0 : !(o.unstable_now() - Mt < at);
    }
    function Ct() {
      if (U = !1, it) {
        var Y = o.unstable_now();
        Mt = Y;
        var I = !0;
        try {
          t: {
            B = !1, q && (q = !1, j(Z), Z = -1), L = !0;
            var P = A;
            try {
              e: {
                for (D(Y), p = s(T); p !== null && !(p.expirationTime > Y && ft()); ) {
                  var yt = p.callback;
                  if (typeof yt == "function") {
                    p.callback = null, A = p.priorityLevel;
                    var mt = yt(
                      p.expirationTime <= Y
                    );
                    if (Y = o.unstable_now(), typeof mt == "function") {
                      p.callback = mt, D(Y), I = !0;
                      break e;
                    }
                    p === s(T) && u(T), D(Y);
                  } else u(T);
                  p = s(T);
                }
                if (p !== null) I = !0;
                else {
                  var ue = s(R);
                  ue !== null && $(
                    V,
                    ue.startTime - Y
                  ), I = !1;
                }
              }
              break t;
            } finally {
              p = null, A = P, L = !1;
            }
            I = void 0;
          }
        } finally {
          I ? ct() : it = !1;
        }
      }
    }
    var ct;
    if (typeof F == "function")
      ct = function() {
        F(Ct);
      };
    else if (typeof MessageChannel < "u") {
      var rt = new MessageChannel(), Q = rt.port2;
      rt.port1.onmessage = Ct, ct = function() {
        Q.postMessage(null);
      };
    } else
      ct = function() {
        J(Ct, 0);
      };
    function $(Y, I) {
      Z = J(function() {
        Y(o.unstable_now());
      }, I);
    }
    o.unstable_IdlePriority = 5, o.unstable_ImmediatePriority = 1, o.unstable_LowPriority = 4, o.unstable_NormalPriority = 3, o.unstable_Profiling = null, o.unstable_UserBlockingPriority = 2, o.unstable_cancelCallback = function(Y) {
      Y.callback = null;
    }, o.unstable_forceFrameRate = function(Y) {
      0 > Y || 125 < Y ? console.error(
        "forceFrameRate takes a positive int between 0 and 125, forcing frame rates higher than 125 fps is not supported"
      ) : at = 0 < Y ? Math.floor(1e3 / Y) : 5;
    }, o.unstable_getCurrentPriorityLevel = function() {
      return A;
    }, o.unstable_next = function(Y) {
      switch (A) {
        case 1:
        case 2:
        case 3:
          var I = 3;
          break;
        default:
          I = A;
      }
      var P = A;
      A = I;
      try {
        return Y();
      } finally {
        A = P;
      }
    }, o.unstable_requestPaint = function() {
      U = !0;
    }, o.unstable_runWithPriority = function(Y, I) {
      switch (Y) {
        case 1:
        case 2:
        case 3:
        case 4:
        case 5:
          break;
        default:
          Y = 3;
      }
      var P = A;
      A = Y;
      try {
        return I();
      } finally {
        A = P;
      }
    }, o.unstable_scheduleCallback = function(Y, I, P) {
      var yt = o.unstable_now();
      switch (typeof P == "object" && P !== null ? (P = P.delay, P = typeof P == "number" && 0 < P ? yt + P : yt) : P = yt, Y) {
        case 1:
          var mt = -1;
          break;
        case 2:
          mt = 250;
          break;
        case 5:
          mt = 1073741823;
          break;
        case 4:
          mt = 1e4;
          break;
        default:
          mt = 5e3;
      }
      return mt = P + mt, Y = {
        id: N++,
        callback: I,
        priorityLevel: Y,
        startTime: P,
        expirationTime: mt,
        sortIndex: -1
      }, P > yt ? (Y.sortIndex = P, h(R, Y), s(T) === null && Y === s(R) && (q ? (j(Z), Z = -1) : q = !0, $(V, P - yt))) : (Y.sortIndex = mt, h(T, Y), B || L || (B = !0, it || (it = !0, ct()))), Y;
    }, o.unstable_shouldYield = ft, o.unstable_wrapCallback = function(Y) {
      var I = A;
      return function() {
        var P = A;
        A = I;
        try {
          return Y.apply(this, arguments);
        } finally {
          A = P;
        }
      };
    };
  })(gr)), gr;
}
var ig;
function Vy() {
  return ig || (ig = 1, mr.exports = Yy()), mr.exports;
}
var vr = { exports: {} }, ht = {};
/**
 * @license React
 * react.production.js
 *
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This source code is licensed under the MIT license found in the
 * LICENSE file in the root directory of this source tree.
 */
var ug;
function Qy() {
  if (ug) return ht;
  ug = 1;
  var o = Symbol.for("react.transitional.element"), h = Symbol.for("react.portal"), s = Symbol.for("react.fragment"), u = Symbol.for("react.strict_mode"), d = Symbol.for("react.profiler"), m = Symbol.for("react.consumer"), g = Symbol.for("react.context"), _ = Symbol.for("react.forward_ref"), T = Symbol.for("react.suspense"), R = Symbol.for("react.memo"), N = Symbol.for("react.lazy"), p = Symbol.for("react.activity"), A = Symbol.for("react.view_transition"), L = Symbol.iterator;
  function B(S) {
    return S === null || typeof S != "object" ? null : (S = L && S[L] || S["@@iterator"], typeof S == "function" ? S : null);
  }
  var q = {
    isMounted: function() {
      return !1;
    },
    enqueueForceUpdate: function() {
    },
    enqueueReplaceState: function() {
    },
    enqueueSetState: function() {
    }
  }, U = Object.assign, J = {};
  function j(S, G, nt) {
    this.props = S, this.context = G, this.refs = J, this.updater = nt || q;
  }
  j.prototype.isReactComponent = {}, j.prototype.setState = function(S, G) {
    if (typeof S != "object" && typeof S != "function" && S != null)
      throw Error(
        "takes an object of state variables to update or a function which returns an object of state variables."
      );
    this.updater.enqueueSetState(this, S, G, "setState");
  }, j.prototype.forceUpdate = function(S) {
    this.updater.enqueueForceUpdate(this, S, "forceUpdate");
  };
  function F() {
  }
  F.prototype = j.prototype;
  function D(S, G, nt) {
    this.props = S, this.context = G, this.refs = J, this.updater = nt || q;
  }
  var V = D.prototype = new F();
  V.constructor = D, U(V, j.prototype), V.isPureReactComponent = !0;
  var it = Array.isArray;
  function Z() {
  }
  var at = { H: null, A: null, T: null, S: null }, Mt = Object.prototype.hasOwnProperty;
  function ft(S, G, nt) {
    var ut = nt.ref;
    return {
      $$typeof: o,
      type: S,
      key: G,
      ref: ut !== void 0 ? ut : null,
      props: nt
    };
  }
  function Ct(S, G) {
    return ft(S.type, G, S.props);
  }
  function ct(S) {
    return typeof S == "object" && S !== null && S.$$typeof === o;
  }
  function rt(S) {
    var G = { "=": "=0", ":": "=2" };
    return "$" + S.replace(/[=:]/g, function(nt) {
      return G[nt];
    });
  }
  var Q = /\/+/g;
  function $(S, G) {
    return typeof S == "object" && S !== null && S.key != null ? rt("" + S.key) : G.toString(36);
  }
  function Y(S) {
    switch (S.status) {
      case "fulfilled":
        return S.value;
      case "rejected":
        throw S.reason;
      default:
        switch (typeof S.status == "string" ? S.then(Z, Z) : (S.status = "pending", S.then(
          function(G) {
            S.status === "pending" && (S.status = "fulfilled", S.value = G);
          },
          function(G) {
            S.status === "pending" && (S.status = "rejected", S.reason = G);
          }
        )), S.status) {
          case "fulfilled":
            return S.value;
          case "rejected":
            throw S.reason;
        }
    }
    throw S;
  }
  function I(S, G, nt, ut, bt) {
    var Ot = typeof S;
    (Ot === "undefined" || Ot === "boolean") && (S = null);
    var Nt = !1;
    if (S === null) Nt = !0;
    else
      switch (Ot) {
        case "bigint":
        case "string":
        case "number":
          Nt = !0;
          break;
        case "object":
          switch (S.$$typeof) {
            case o:
            case h:
              Nt = !0;
              break;
            case N:
              return Nt = S._init, I(
                Nt(S._payload),
                G,
                nt,
                ut,
                bt
              );
          }
      }
    if (Nt)
      return bt = bt(S), Nt = ut === "" ? "." + $(S, 0) : ut, it(bt) ? (nt = "", Nt != null && (nt = Nt.replace(Q, "$&/") + "/"), I(bt, G, nt, "", function(Pe) {
        return Pe;
      })) : bt != null && (ct(bt) && (bt = Ct(
        bt,
        nt + (bt.key == null || S && S.key === bt.key ? "" : ("" + bt.key).replace(
          Q,
          "$&/"
        ) + "/") + Nt
      )), G.push(bt)), 1;
    Nt = 0;
    var et = ut === "" ? "." : ut + ":";
    if (it(S))
      for (var dt = 0; dt < S.length; dt++)
        ut = S[dt], Ot = et + $(ut, dt), Nt += I(
          ut,
          G,
          nt,
          Ot,
          bt
        );
    else if (dt = B(S), typeof dt == "function")
      for (S = dt.call(S), dt = 0; !(ut = S.next()).done; )
        ut = ut.value, Ot = et + $(ut, dt++), Nt += I(
          ut,
          G,
          nt,
          Ot,
          bt
        );
    else if (Ot === "object") {
      if (typeof S.then == "function")
        return I(
          Y(S),
          G,
          nt,
          ut,
          bt
        );
      throw G = String(S), Error(
        "Objects are not valid as a React child (found: " + (G === "[object Object]" ? "object with keys {" + Object.keys(S).join(", ") + "}" : G) + "). If you meant to render a collection of children, use an array instead."
      );
    }
    return Nt;
  }
  function P(S, G, nt) {
    if (S == null) return S;
    var ut = [], bt = 0;
    return I(S, ut, "", "", function(Ot) {
      return G.call(nt, Ot, bt++);
    }), ut;
  }
  function yt(S) {
    if (S._status === -1) {
      var G = S._result, nt = G();
      nt.then(
        function(ut) {
          (S._status === 0 || S._status === -1) && (S._status = 1, S._result = ut, nt.status === void 0 && (nt.status = "fulfilled", nt.value = ut));
        },
        function(ut) {
          (S._status === 0 || S._status === -1) && (S._status = 2, S._result = ut, nt.status === void 0 && (nt.status = "rejected", nt.reason = ut));
        }
      ), S._status === -1 && (S._status = 0, S._result = nt);
    }
    if (S._status === 1) return S._result.default;
    throw S._result;
  }
  var mt = typeof reportError == "function" ? reportError : function(S) {
    if (typeof window == "object" && typeof window.ErrorEvent == "function") {
      var G = new window.ErrorEvent("error", {
        bubbles: !0,
        cancelable: !0,
        message: typeof S == "object" && S !== null && typeof S.message == "string" ? String(S.message) : String(S),
        error: S
      });
      if (!window.dispatchEvent(G)) return;
    } else if (typeof process == "object" && typeof process.emit == "function") {
      process.emit("uncaughtException", S);
      return;
    }
    console.error(S);
  };
  function ue(S) {
    var G = at.T, nt = {};
    nt.types = G !== null ? G.types : null, at.T = nt;
    try {
      var ut = S(), bt = at.S;
      bt !== null && bt(nt, ut), typeof ut == "object" && ut !== null && typeof ut.then == "function" && ut.then(Z, mt);
    } catch (Ot) {
      mt(Ot);
    } finally {
      G !== null && nt.types !== null && (G.types = nt.types), at.T = G;
    }
  }
  function _e(S) {
    var G = at.T;
    if (G !== null) {
      var nt = G.types;
      nt === null ? G.types = [S] : nt.indexOf(S) === -1 && nt.push(S);
    } else ue(_e.bind(null, S));
  }
  var Ol = {
    map: P,
    forEach: function(S, G, nt) {
      P(
        S,
        function() {
          G.apply(this, arguments);
        },
        nt
      );
    },
    count: function(S) {
      var G = 0;
      return P(S, function() {
        G++;
      }), G;
    },
    toArray: function(S) {
      return P(S, function(G) {
        return G;
      }) || [];
    },
    only: function(S) {
      if (!ct(S))
        throw Error(
          "React.Children.only expected to receive a single React element child."
        );
      return S;
    }
  };
  return ht.Activity = p, ht.Children = Ol, ht.Component = j, ht.Fragment = s, ht.Profiler = d, ht.PureComponent = D, ht.StrictMode = u, ht.Suspense = T, ht.ViewTransition = A, ht.__CLIENT_INTERNALS_DO_NOT_USE_OR_WARN_USERS_THEY_CANNOT_UPGRADE = at, ht.__COMPILER_RUNTIME = {
    __proto__: null,
    c: function(S) {
      return at.H.useMemoCache(S);
    }
  }, ht.addTransitionType = _e, ht.cache = function(S) {
    return function() {
      return S.apply(null, arguments);
    };
  }, ht.cacheSignal = function() {
    return null;
  }, ht.cloneElement = function(S, G, nt) {
    if (S == null)
      throw Error(
        "The argument must be a React element, but you passed " + S + "."
      );
    var ut = U({}, S.props), bt = S.key;
    if (G != null)
      for (Ot in G.key !== void 0 && (bt = "" + G.key), G)
        !Mt.call(G, Ot) || Ot === "key" || Ot === "__self" || Ot === "__source" || Ot === "ref" && G.ref === void 0 || (ut[Ot] = G[Ot]);
    var Ot = arguments.length - 2;
    if (Ot === 1) ut.children = nt;
    else if (1 < Ot) {
      for (var Nt = Array(Ot), et = 0; et < Ot; et++)
        Nt[et] = arguments[et + 2];
      ut.children = Nt;
    }
    return ft(S.type, bt, ut);
  }, ht.createContext = function(S) {
    return S = {
      $$typeof: g,
      _currentValue: S,
      _currentValue2: S,
      _threadCount: 0,
      Provider: null,
      Consumer: null
    }, S.Provider = S, S.Consumer = {
      $$typeof: m,
      _context: S
    }, S;
  }, ht.createElement = function(S, G, nt) {
    var ut, bt = {}, Ot = null;
    if (G != null)
      for (ut in G.key !== void 0 && (Ot = "" + G.key), G)
        Mt.call(G, ut) && ut !== "key" && ut !== "__self" && ut !== "__source" && (bt[ut] = G[ut]);
    var Nt = arguments.length - 2;
    if (Nt === 1) bt.children = nt;
    else if (1 < Nt) {
      for (var et = Array(Nt), dt = 0; dt < Nt; dt++)
        et[dt] = arguments[dt + 2];
      bt.children = et;
    }
    if (S && S.defaultProps)
      for (ut in Nt = S.defaultProps, Nt)
        bt[ut] === void 0 && (bt[ut] = Nt[ut]);
    return ft(S, Ot, bt);
  }, ht.createRef = function() {
    return { current: null };
  }, ht.forwardRef = function(S) {
    return { $$typeof: _, render: S };
  }, ht.isValidElement = ct, ht.lazy = function(S) {
    return {
      $$typeof: N,
      _payload: { _status: -1, _result: S },
      _init: yt
    };
  }, ht.memo = function(S, G) {
    return {
      $$typeof: R,
      type: S,
      compare: G === void 0 ? null : G
    };
  }, ht.startTransition = ue, ht.unstable_useCacheRefresh = function() {
    return at.H.useCacheRefresh();
  }, ht.use = function(S) {
    return at.H.use(S);
  }, ht.useActionState = function(S, G, nt) {
    return at.H.useActionState(S, G, nt);
  }, ht.useCallback = function(S, G) {
    return at.H.useCallback(S, G);
  }, ht.useContext = function(S) {
    return at.H.useContext(S);
  }, ht.useDebugValue = function() {
  }, ht.useDeferredValue = function(S, G) {
    return at.H.useDeferredValue(S, G);
  }, ht.useEffect = function(S, G) {
    return at.H.useEffect(S, G);
  }, ht.useEffectEvent = function(S) {
    return at.H.useEffectEvent(S);
  }, ht.useId = function() {
    return at.H.useId();
  }, ht.useImperativeHandle = function(S, G, nt) {
    return at.H.useImperativeHandle(S, G, nt);
  }, ht.useInsertionEffect = function(S, G) {
    return at.H.useInsertionEffect(S, G);
  }, ht.useLayoutEffect = function(S, G) {
    return at.H.useLayoutEffect(S, G);
  }, ht.useMemo = function(S, G) {
    return at.H.useMemo(S, G);
  }, ht.useOptimistic = function(S, G) {
    return at.H.useOptimistic(S, G);
  }, ht.useReducer = function(S, G, nt) {
    return at.H.useReducer(S, G, nt);
  }, ht.useRef = function(S) {
    return at.H.useRef(S);
  }, ht.useState = function(S) {
    return at.H.useState(S);
  }, ht.useSyncExternalStore = function(S, G, nt) {
    return at.H.useSyncExternalStore(
      S,
      G,
      nt
    );
  }, ht.useTransition = function() {
    return at.H.useTransition();
  }, ht.version = "19.3.1", ht;
}
var sg;
function Dr() {
  return sg || (sg = 1, vr.exports = Qy()), vr.exports;
}
var yr = { exports: {} }, me = {};
/**
 * @license React
 * react-dom.production.js
 *
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This source code is licensed under the MIT license found in the
 * LICENSE file in the root directory of this source tree.
 */
var cg;
function Xy() {
  if (cg) return me;
  cg = 1;
  var o = Dr();
  function h(N) {
    var p = "https://react.dev/errors/" + N;
    if (1 < arguments.length) {
      p += "?args[]=" + encodeURIComponent(arguments[1]);
      for (var A = 2; A < arguments.length; A++)
        p += "&args[]=" + encodeURIComponent(arguments[A]);
    }
    return "Minified React error #" + N + "; visit " + p + " for the full message or use the non-minified dev environment for full errors and additional helpful warnings.";
  }
  function s() {
  }
  var u = {
    d: {
      f: s,
      r: function() {
        throw Error(h(522));
      },
      D: s,
      C: s,
      L: s,
      m: s,
      X: s,
      S: s,
      M: s
    },
    p: 0,
    findDOMNode: null
  }, d = Symbol.for("react.portal"), m = Symbol.for("react.recoverable"), g = Symbol.for("react.optimistic_key");
  function _(N, p, A) {
    var L = 3 < arguments.length && arguments[3] !== void 0 ? arguments[3] : null;
    return {
      $$typeof: d,
      key: L == null ? null : L === g ? g : "" + L,
      children: N,
      containerInfo: p,
      implementation: A
    };
  }
  var T = o.__CLIENT_INTERNALS_DO_NOT_USE_OR_WARN_USERS_THEY_CANNOT_UPGRADE;
  function R(N, p) {
    if (N === "font") return "";
    if (typeof p == "string")
      return p === "use-credentials" ? p : "";
  }
  return me.__DOM_INTERNALS_DO_NOT_USE_OR_WARN_USERS_THEY_CANNOT_UPGRADE = u, me.browser = function(N) {
    return { $$typeof: m, _reason: N };
  }, me.createPortal = function(N, p) {
    var A = 2 < arguments.length && arguments[2] !== void 0 ? arguments[2] : null;
    if (!p || p.nodeType !== 1 && p.nodeType !== 9 && p.nodeType !== 11)
      throw Error(h(299));
    return _(N, p, null, A);
  }, me.flushSync = function(N) {
    var p = T.T, A = u.p;
    try {
      if (T.T = null, u.p = 2, N) return N();
    } finally {
      T.T = p, u.p = A, u.d.f();
    }
  }, me.preconnect = function(N, p) {
    typeof N == "string" && (p ? (p = p.crossOrigin, p = typeof p == "string" ? p === "use-credentials" ? p : "" : void 0) : p = null, u.d.C(N, p));
  }, me.prefetchDNS = function(N) {
    typeof N == "string" && u.d.D(N);
  }, me.preinit = function(N, p) {
    if (typeof N == "string" && p && typeof p.as == "string") {
      var A = p.as, L = R(A, p.crossOrigin), B = typeof p.integrity == "string" ? p.integrity : void 0, q = typeof p.fetchPriority == "string" ? p.fetchPriority : void 0;
      A === "style" ? u.d.S(
        N,
        typeof p.precedence == "string" ? p.precedence : void 0,
        {
          crossOrigin: L,
          integrity: B,
          fetchPriority: q
        }
      ) : A === "script" && u.d.X(N, {
        crossOrigin: L,
        integrity: B,
        fetchPriority: q,
        nonce: typeof p.nonce == "string" ? p.nonce : void 0
      });
    }
  }, me.preinitModule = function(N, p) {
    if (typeof N == "string")
      if (typeof p == "object" && p !== null) {
        if (p.as == null || p.as === "script") {
          var A = R(
            p.as,
            p.crossOrigin
          );
          u.d.M(N, {
            crossOrigin: A,
            integrity: typeof p.integrity == "string" ? p.integrity : void 0,
            nonce: typeof p.nonce == "string" ? p.nonce : void 0,
            fetchPriority: typeof p.fetchPriority == "string" ? p.fetchPriority : void 0
          });
        }
      } else p == null && u.d.M(N);
  }, me.preload = function(N, p) {
    if (typeof N == "string" && typeof p == "object" && p !== null && typeof p.as == "string") {
      var A = p.as, L = R(A, p.crossOrigin);
      u.d.L(N, A, {
        crossOrigin: L,
        integrity: typeof p.integrity == "string" ? p.integrity : void 0,
        nonce: typeof p.nonce == "string" ? p.nonce : void 0,
        type: typeof p.type == "string" ? p.type : void 0,
        fetchPriority: typeof p.fetchPriority == "string" ? p.fetchPriority : void 0,
        referrerPolicy: typeof p.referrerPolicy == "string" ? p.referrerPolicy : void 0,
        imageSrcSet: typeof p.imageSrcSet == "string" ? p.imageSrcSet : void 0,
        imageSizes: typeof p.imageSizes == "string" ? p.imageSizes : void 0,
        media: typeof p.media == "string" ? p.media : void 0
      });
    }
  }, me.preloadModule = function(N, p) {
    if (typeof N == "string")
      if (p) {
        var A = R(p.as, p.crossOrigin);
        u.d.m(N, {
          as: typeof p.as == "string" && p.as !== "script" ? p.as : void 0,
          crossOrigin: A,
          integrity: typeof p.integrity == "string" ? p.integrity : void 0,
          nonce: typeof p.nonce == "string" ? p.nonce : void 0,
          fetchPriority: typeof p.fetchPriority == "string" ? p.fetchPriority : void 0
        });
      } else u.d.m(N);
  }, me.requestFormReset = function(N) {
    u.d.r(N);
  }, me.unstable_batchedUpdates = function(N, p) {
    return N(p);
  }, me.useFormState = function(N, p, A) {
    return T.H.useFormState(N, p, A);
  }, me.useFormStatus = function() {
    return T.H.useHostTransitionStatus();
  }, me.version = "19.3.1", me;
}
var og;
function Dg() {
  if (og) return yr.exports;
  og = 1;
  function o() {
    if (!(typeof __REACT_DEVTOOLS_GLOBAL_HOOK__ > "u" || typeof __REACT_DEVTOOLS_GLOBAL_HOOK__.checkDCE != "function"))
      try {
        __REACT_DEVTOOLS_GLOBAL_HOOK__.checkDCE(o);
      } catch (h) {
        console.error(h);
      }
  }
  return o(), yr.exports = Xy(), yr.exports;
}
/**
 * @license React
 * react-dom-client.production.js
 *
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This source code is licensed under the MIT license found in the
 * LICENSE file in the root directory of this source tree.
 */
var rg;
function Zy() {
  if (rg) return Ki;
  rg = 1;
  var o = Vy(), h = Dr(), s = Dg();
  function u(t) {
    var e = "https://react.dev/errors/" + t;
    if (1 < arguments.length) {
      e += "?args[]=" + encodeURIComponent(arguments[1]);
      for (var l = 2; l < arguments.length; l++)
        e += "&args[]=" + encodeURIComponent(arguments[l]);
    }
    return "Minified React error #" + t + "; visit " + e + " for the full message or use the non-minified dev environment for full errors and additional helpful warnings.";
  }
  function d(t) {
    return !(!t || t.nodeType !== 1 && t.nodeType !== 9 && t.nodeType !== 11);
  }
  function m(t) {
    for (var e = t, l = e; l && !l.alternate; )
      e = l, (e.flags & 4098) !== 0 && (t = e.return), l = e.return;
    for (; e.return; ) e = e.return;
    return e.tag === 3 ? t : null;
  }
  function g(t) {
    if (t.tag === 13) {
      var e = t.memoizedState;
      if (e === null && (t = t.alternate, t !== null && (e = t.memoizedState)), e !== null) return e.dehydrated;
    }
    return null;
  }
  function _(t) {
    if (t.tag === 31) {
      var e = t.memoizedState;
      if (e === null && (t = t.alternate, t !== null && (e = t.memoizedState)), e !== null) return e.dehydrated;
    }
    return null;
  }
  function T(t) {
    if (m(t) !== t)
      throw Error(u(188));
  }
  function R(t) {
    var e = t.alternate;
    if (!e) {
      if (e = m(t), e === null) throw Error(u(188));
      return e !== t ? null : t;
    }
    for (var l = t, a = e; ; ) {
      var n = l.return;
      if (n === null) break;
      var i = n.alternate;
      if (i === null) {
        if (a = n.return, a !== null) {
          l = a;
          continue;
        }
        break;
      }
      if (n.child === i.child) {
        for (i = n.child; i; ) {
          if (i === l) return T(n), t;
          if (i === a) return T(n), e;
          i = i.sibling;
        }
        throw Error(u(188));
      }
      if (l.return !== a.return) l = n, a = i;
      else {
        for (var c = !1, r = n.child; r; ) {
          if (r === l) {
            c = !0, l = n, a = i;
            break;
          }
          if (r === a) {
            c = !0, a = n, l = i;
            break;
          }
          r = r.sibling;
        }
        if (!c) {
          for (r = i.child; r; ) {
            if (r === l) {
              c = !0, l = i, a = n;
              break;
            }
            if (r === a) {
              c = !0, a = i, l = n;
              break;
            }
            r = r.sibling;
          }
          if (!c) throw Error(u(189));
        }
      }
      if (l.alternate !== a) throw Error(u(190));
    }
    if (l.tag !== 3) throw Error(u(188));
    return l.stateNode.current === l ? t : e;
  }
  function N(t) {
    var e = t.tag;
    if (e === 5 || e === 26 || e === 27 || e === 6) return t;
    for (t = t.child; t !== null; ) {
      if (e = N(t), e !== null) return e;
      t = t.sibling;
    }
    return null;
  }
  function p(t, e, l, a, n, i) {
    for (; t !== null; ) {
      if ((t.tag === 5 || t.tag === 27 || t.tag === 6) && l(t, a, n, i) || (t.tag !== 22 || t.memoizedState === null) && (e || t.tag !== 5 && t.tag !== 27) && p(
        t.child,
        e,
        l,
        a,
        n,
        i
      ))
        return !0;
      t = t.sibling;
    }
    return !1;
  }
  function A(t) {
    for (t = t.return; t !== null; ) {
      if (t.tag === 3 || t.tag === 5 || t.tag === 27) return t;
      t = t.return;
    }
    return null;
  }
  function L(t) {
    var e = !1;
    for (t = t.return; t !== null && (t.tag === 4 && (e = !0), !(t.tag === 3 || t.tag === 5 || t.tag === 27)); )
      t = t.return;
    return e;
  }
  function B(t) {
    var e = [null, null], l = A(t);
    return l === null || q(
      e,
      t,
      l.child,
      { foundSelf: !1 }
    ), e;
  }
  function q(t, e, l, a) {
    for (; l !== null; ) {
      if (l === e) a.foundSelf = !0;
      else if (l.tag === 5 || l.tag === 27 || l.tag === 6) {
        if (a.foundSelf) return t[1] = l, !0;
        t[0] = l;
      } else if ((l.tag !== 22 || l.memoizedState === null) && q(
        t,
        e,
        l.child,
        a
      ))
        return !0;
      l = l.sibling;
    }
    return !1;
  }
  function U(t) {
    switch (t.tag) {
      case 5:
      case 27:
      case 6:
        return t.stateNode;
      case 3:
        return t.stateNode.containerInfo;
      default:
        throw Error(u(559));
    }
  }
  var J = null, j = null;
  function F(t, e, l) {
    return t === l ? !0 : t === e ? (J = t, !0) : !1;
  }
  function D(t, e, l) {
    return t === l ? (j = t, !1) : t === e ? (j !== null && (J = t), !0) : !1;
  }
  function V(t) {
    if (t === null) return null;
    do
      t = t === null ? null : t.return;
    while (t && t.tag !== 5 && t.tag !== 27 && t.tag !== 3);
    return t || null;
  }
  function it(t, e, l) {
    for (var a = 0, n = t; n; n = l(n)) a++;
    n = 0;
    for (var i = e; i; i = l(i)) n++;
    for (; 0 < a - n; ) t = l(t), a--;
    for (; 0 < n - a; ) e = l(e), n--;
    for (; a--; ) {
      if (t === e || e !== null && t === e.alternate)
        return t;
      t = l(t), e = l(e);
    }
    return null;
  }
  var Z = Object.assign, at = Symbol.for("react.element"), Mt = Symbol.for("react.transitional.element"), ft = Symbol.for("react.portal"), Ct = Symbol.for("react.fragment"), ct = Symbol.for("react.strict_mode"), rt = Symbol.for("react.profiler"), Q = Symbol.for("react.consumer"), $ = Symbol.for("react.context"), Y = Symbol.for("react.forward_ref"), I = Symbol.for("react.suspense"), P = Symbol.for("react.suspense_list"), yt = Symbol.for("react.memo"), mt = Symbol.for("react.lazy"), ue = Symbol.for("react.activity"), _e = Symbol.for("react.legacy_hidden"), Ol = Symbol.for("react.memo_cache_sentinel"), S = Symbol.for("react.view_transition"), G = Symbol.for("react.recoverable"), nt = Symbol.iterator;
  function ut(t) {
    return t === null || typeof t != "object" ? null : (t = nt && t[nt] || t["@@iterator"], typeof t == "function" ? t : null);
  }
  var bt = Symbol.for("react.client.reference");
  function Ot(t) {
    if (t == null) return null;
    if (typeof t == "function")
      return t.$$typeof === bt ? null : t.displayName || t.name || null;
    if (typeof t == "string") return t;
    switch (t) {
      case Ct:
        return "Fragment";
      case rt:
        return "Profiler";
      case ct:
        return "StrictMode";
      case I:
        return "Suspense";
      case P:
        return "SuspenseList";
      case ue:
        return "Activity";
      case S:
        return "ViewTransition";
    }
    if (typeof t == "object")
      switch (t.$$typeof) {
        case ft:
          return "Portal";
        case $:
          return t.displayName || "Context";
        case Q:
          return (t._context.displayName || "Context") + ".Consumer";
        case Y:
          var e = t.render;
          return t = t.displayName, t || (t = e.displayName || e.name || "", t = t !== "" ? "ForwardRef(" + t + ")" : "ForwardRef"), t;
        case yt:
          return e = t.displayName || null, e !== null ? e : Ot(t.type) || "Memo";
        case mt:
          e = t._payload, t = t._init;
          try {
            return Ot(t(e));
          } catch {
          }
      }
    return null;
  }
  var Nt = Array.isArray, et = h.__CLIENT_INTERNALS_DO_NOT_USE_OR_WARN_USERS_THEY_CANNOT_UPGRADE, dt = s.__DOM_INTERNALS_DO_NOT_USE_OR_WARN_USERS_THEY_CANNOT_UPGRADE, Pe = {
    pending: !1,
    data: null,
    method: null,
    action: null
  }, Fn = [], Zl = -1;
  function Ge(t) {
    return { current: t };
  }
  function $t(t) {
    0 > Zl || (t.current = Fn[Zl], Fn[Zl] = null, Zl--);
  }
  function pt(t, e) {
    Zl++, Fn[Zl] = t.current, t.current = e;
  }
  var ee = Ge(null), tl = Ge(null), Ye = Ge(null), Tt = Ge(null);
  function Kl(t, e) {
    switch (pt(Ye, e), pt(tl, t), pt(ee, null), e.nodeType) {
      case 9:
      case 11:
        t = (t = e.documentElement) && (t = t.namespaceURI) ? fm(t) : 0;
        break;
      default:
        if (t = e.tagName, e = e.namespaceURI)
          e = fm(e), t = dm(e, t);
        else
          switch (t) {
            case "svg":
              t = 1;
              break;
            case "math":
              t = 2;
              break;
            default:
              t = 0;
          }
    }
    $t(ee), pt(ee, t);
  }
  function Jl() {
    $t(ee), $t(tl), $t(Ye);
  }
  function ka(t) {
    var e = t.memoizedState;
    e !== null && (Gn._currentValue = e.memoizedState, pt(Tt, t)), e = ee.current;
    var l = dm(e, t.type);
    e !== l && (pt(tl, t), pt(ee, l));
  }
  function Ia(t) {
    tl.current === t && ($t(ee), $t(tl)), Tt.current === t && ($t(Tt), Gn._currentValue = Pe);
  }
  var $n, Pi;
  function ol(t) {
    if ($n === void 0)
      try {
        throw Error();
      } catch (l) {
        var e = l.stack.trim().match(/\n( *(at )?)/);
        $n = e && e[1] || "", Pi = -1 < l.stack.indexOf(`
    at`) ? " (<anonymous>)" : -1 < l.stack.indexOf("@") ? "@unknown:0:0" : "";
      }
    return `
` + $n + t + Pi;
  }
  var Ae = !1;
  function el(t, e) {
    if (!t || Ae) return "";
    Ae = !0;
    var l = Error.prepareStackTrace;
    Error.prepareStackTrace = void 0;
    try {
      var a = {
        DetermineComponentFrameRoot: function() {
          try {
            if (e) {
              var w = function() {
                throw Error();
              };
              if (Object.defineProperty(w.prototype, "props", {
                set: function() {
                  throw Error();
                }
              }), typeof Reflect == "object" && Reflect.construct) {
                try {
                  Reflect.construct(w, []);
                } catch (k) {
                  var E = k;
                }
                Reflect.construct(t, [], w);
              } else {
                try {
                  w.call();
                } catch (k) {
                  E = k;
                }
                w = !1;
                try {
                  var M = Object.getOwnPropertyDescriptor(
                    t.prototype,
                    "props"
                  );
                  Object.defineProperty(t.prototype, "props", {
                    configurable: !0,
                    set: function() {
                      throw Error();
                    }
                  }), w = !0, new t();
                } finally {
                  w && (M !== void 0 ? Object.defineProperty(t.prototype, "props", M) : delete t.prototype.props);
                }
              }
            } else {
              try {
                throw Error();
              } catch (k) {
                E = k;
              }
              (w = t()) && typeof w.catch == "function" && w.catch(function() {
              });
            }
          } catch (k) {
            if (k && E && typeof k.stack == "string")
              return [k.stack, E.stack];
          }
          return [null, null];
        }
      };
      a.DetermineComponentFrameRoot.displayName = "DetermineComponentFrameRoot";
      var n = Object.getOwnPropertyDescriptor(
        a.DetermineComponentFrameRoot,
        "name"
      );
      n && n.configurable && Object.defineProperty(
        a.DetermineComponentFrameRoot,
        "name",
        { value: "DetermineComponentFrameRoot" }
      );
      var i = a.DetermineComponentFrameRoot(), c = i[0], r = i[1];
      if (c && r) {
        var v = c.split(`
`), z = r.split(`
`);
        for (n = a = 0; a < v.length && !v[a].includes("DetermineComponentFrameRoot"); )
          a++;
        for (; n < z.length && !z[n].includes(
          "DetermineComponentFrameRoot"
        ); )
          n++;
        if (a === v.length || n === z.length)
          for (a = v.length - 1, n = z.length - 1; 1 <= a && 0 <= n && v[a] !== z[n]; )
            n--;
        for (; 1 <= a && 0 <= n; a--, n--)
          if (v[a] !== z[n]) {
            if (a !== 1 || n !== 1)
              do
                if (a--, n--, 0 > n || v[a] !== z[n]) {
                  var C = `
` + v[a].replace(" at new ", " at ");
                  return t.displayName && C.includes("<anonymous>") && (C = C.replace("<anonymous>", t.displayName)), C;
                }
              while (1 <= a && 0 <= n);
            break;
          }
      }
    } finally {
      Ae = !1, Error.prepareStackTrace = l;
    }
    return (l = t ? t.displayName || t.name : "") ? ol(l) : "";
  }
  function Us(t, e) {
    switch (t.tag) {
      case 26:
      case 27:
      case 5:
        return ol(t.type);
      case 16:
        return ol("Lazy");
      case 13:
        return t.child !== e && e !== null ? ol("Suspense Fallback") : ol("Suspense");
      case 19:
        return ol("SuspenseList");
      case 0:
      case 15:
        return el(t.type, !1);
      case 11:
        return el(t.type.render, !1);
      case 1:
        return el(t.type, !0);
      case 31:
        return ol("Activity");
      case 30:
        return ol("ViewTransition");
      default:
        return "";
    }
  }
  function Pn(t) {
    try {
      var e = "", l = null;
      do
        e += Us(t, l), l = t, t = t.return;
      while (t);
      return e;
    } catch (a) {
      return `
Error generating stack: ` + a.message + `
` + a.stack;
    }
  }
  var Wa = Object.prototype.hasOwnProperty, Fa = o.unstable_scheduleCallback, ti = o.unstable_cancelCallback, tu = o.unstable_shouldYield, eu = o.unstable_requestPaint, ve = o.unstable_now, Hs = o.unstable_getCurrentPriorityLevel, lu = o.unstable_ImmediatePriority, au = o.unstable_UserBlockingPriority, Ea = o.unstable_NormalPriority, ws = o.unstable_LowPriority, nu = o.unstable_IdlePriority, iu = o.log, $a = o.unstable_setDisableYieldValue, Nl = null, se = null;
  function Ve(t) {
    if (typeof iu == "function" && $a(t), se && typeof se.setStrictMode == "function")
      try {
        se.setStrictMode(Nl, t);
      } catch {
      }
  }
  var Pt = Math.clz32 ? Math.clz32 : jl, xa = Math.log, qs = Math.LN2;
  function jl(t) {
    return t >>>= 0, t === 0 ? 32 : 31 - (xa(t) / qs | 0) | 0;
  }
  var kl = 256, za = 262144, Il = 4194304;
  function rl(t) {
    var e = t & 42;
    if (e !== 0) return e;
    switch (t & -t) {
      case 1:
        return 1;
      case 2:
        return 2;
      case 4:
        return 4;
      case 8:
        return 8;
      case 16:
        return 16;
      case 32:
        return 32;
      case 64:
        return 64;
      case 128:
        return 128;
      case 256:
      case 512:
      case 1024:
      case 2048:
      case 4096:
      case 8192:
      case 16384:
      case 32768:
      case 65536:
      case 131072:
        return t & -t;
      case 262144:
      case 524288:
      case 1048576:
      case 2097152:
        return t & 3932160;
      case 4194304:
      case 8388608:
      case 16777216:
      case 33554432:
        return t & 62914560;
      case 67108864:
        return 67108864;
      case 134217728:
        return 134217728;
      case 268435456:
        return 268435456;
      case 536870912:
        return 536870912;
      case 1073741824:
        return 0;
      default:
        return t;
    }
  }
  function Ta(t, e, l) {
    var a = t.pendingLanes;
    if (a === 0) return 0;
    var n = 0, i = t.suspendedLanes, c = t.pingedLanes;
    t = t.warmLanes;
    var r = a & 134217727;
    return r !== 0 ? (a = r & ~i, a !== 0 ? n = rl(a) : (c &= r, c !== 0 ? n = rl(c) : l || (l = r & ~t, l !== 0 && (n = rl(l))))) : (r = a & ~i, r !== 0 ? n = rl(r) : c !== 0 ? n = rl(c) : l || (l = a & ~t, l !== 0 && (n = rl(l)))), n === 0 ? 0 : e !== 0 && e !== n && (e & i) === 0 && (i = n & -n, l = e & -e, i >= l || i === 32 && (l & 4194048) !== 0) ? e : n;
  }
  function y(t, e) {
    return (t.pendingLanes & ~(t.suspendedLanes & ~t.pingedLanes) & e) === 0;
  }
  function X(t, e) {
    (e & 8) !== 0 && (e |= e & 32);
    var l = t.entangledLanes;
    if (l !== 0)
      for (t = t.entanglements, l &= e; 0 < l; ) {
        var a = 31 - Pt(l), n = 1 << a;
        e |= t[a], l &= ~n;
      }
    return e;
  }
  function lt(t, e) {
    switch (t) {
      case 1:
      case 2:
      case 4:
      case 8:
      case 64:
        return e + 250;
      case 16:
      case 32:
      case 128:
      case 256:
      case 512:
      case 1024:
      case 2048:
      case 4096:
      case 8192:
      case 16384:
      case 32768:
      case 65536:
      case 131072:
      case 262144:
      case 524288:
      case 1048576:
      case 2097152:
        return e + 5e3;
      case 4194304:
      case 8388608:
      case 16777216:
      case 33554432:
        return -1;
      case 67108864:
      case 134217728:
      case 268435456:
      case 536870912:
      case 1073741824:
        return -1;
      default:
        return -1;
    }
  }
  function Ee() {
    var t = Il;
    return Il <<= 1, (Il & 62914560) === 0 && (Il = 4194304), t;
  }
  function ll(t) {
    for (var e = [], l = 0; 31 > l; l++) e.push(t);
    return e;
  }
  function fl(t, e) {
    t.pendingLanes |= e, e !== 268435456 && (t.suspendedLanes = 0, t.pingedLanes = 0, t.warmLanes = 0);
  }
  function Bs(t, e, l, a, n, i) {
    var c = t.pendingLanes;
    t.pendingLanes = l, t.suspendedLanes = 0, t.pingedLanes = 0, t.warmLanes = 0, t.expiredLanes &= l, t.entangledLanes &= l, t.errorRecoveryDisabledLanes &= l, t.shellSuspendCounter = 0;
    var r = t.entanglements, v = t.expirationTimes, z = t.hiddenUpdates;
    for (l = c & ~l; 0 < l; ) {
      var C = 31 - Pt(l), w = 1 << C;
      r[C] = 0, v[C] = -1;
      var E = z[C];
      if (E !== null)
        for (z[C] = null, C = 0; C < E.length; C++) {
          var M = E[C];
          M !== null && (M.lane &= -536870913);
        }
      l &= ~w;
    }
    a !== 0 && Br(t, a, 0), i !== 0 && n === 0 && t.tag !== 0 && (t.suspendedLanes |= i & ~(c & ~e));
  }
  function Br(t, e, l) {
    t.pendingLanes |= e, t.suspendedLanes &= ~e;
    var a = 31 - Pt(e);
    t.entangledLanes |= e, t.entanglements[a] = t.entanglements[a] | 1073741824 | l & 261930;
  }
  function Lr(t, e) {
    var l = t.entangledLanes |= e;
    for (t = t.entanglements; l; ) {
      var a = 31 - Pt(l), n = 1 << a;
      n & e | t[a] & e && (t[a] |= e), l &= ~n;
    }
  }
  function Gr(t, e) {
    var l = e & -e;
    return l = (l & 42) !== 0 ? 1 : Ls(l), (l & (t.suspendedLanes | e)) !== 0 ? 0 : l;
  }
  function Ls(t) {
    switch (t) {
      case 2:
        t = 1;
        break;
      case 8:
        t = 4;
        break;
      case 32:
        t = 16;
        break;
      case 256:
      case 512:
      case 1024:
      case 2048:
      case 4096:
      case 8192:
      case 16384:
      case 32768:
      case 65536:
      case 131072:
      case 262144:
      case 524288:
      case 1048576:
      case 2097152:
      case 4194304:
      case 8388608:
      case 16777216:
      case 33554432:
        t = 128;
        break;
      case 268435456:
        t = 134217728;
        break;
      default:
        t = 0;
    }
    return t;
  }
  function Gs(t) {
    return t &= -t, 2 < t ? 8 < t ? (t & 134217727) !== 0 ? 32 : 268435456 : 8 : 2;
  }
  function Yr() {
    var t = dt.p;
    return t !== 0 ? t : (t = window.event, t === void 0 ? 32 : Im(t.type));
  }
  function Vr(t, e) {
    var l = dt.p;
    try {
      return dt.p = t, e();
    } finally {
      dt.p = l;
    }
  }
  var Ml = Math.random().toString(36).slice(2), ce = "__reactFiber$" + Ml, xe = "__reactProps$" + Ml, Pa = "__reactContainer$" + Ml, Qr = "__reactEvents$" + Ml, t0 = "__reactListeners$" + Ml, e0 = "__reactHandles$" + Ml, Xr = "__reactResources$" + Ml, ei = "__reactMarker$" + Ml, uu = "__reactLoad$" + Ml;
  function su(t) {
    delete t[ce], delete t[xe], delete t[t0], delete t[e0];
  }
  function Oa(t) {
    var e;
    if (e = t[ce]) return e;
    for (var l = t.parentNode; l; ) {
      if (e = l[Pa] || l[ce]) {
        if (l = e.alternate, e.child !== null || l !== null && l.child !== null)
          for (t = Mm(t); t !== null; ) {
            if (l = t[ce]) return l;
            t = Mm(t);
          }
        return e;
      }
      t = l, l = t.parentNode;
    }
    return null;
  }
  function tn(t) {
    if (t = t[ce] || t[Pa]) {
      var e = t.tag;
      if (e === 5 || e === 6 || e === 13 || e === 31 || e === 26 || e === 27 || e === 3)
        return t;
    }
    return null;
  }
  function li(t) {
    var e = t.tag;
    if (e === 5 || e === 26 || e === 27 || e === 6) return t.stateNode;
    throw Error(u(33));
  }
  function en(t) {
    var e = t[Xr];
    return e || (e = t[Xr] = { hoistableStyles: /* @__PURE__ */ new Map(), hoistableScripts: /* @__PURE__ */ new Map() }), e;
  }
  function le(t) {
    t[ei] = !0;
  }
  function Zr(t) {
    t[uu] = void 0;
  }
  var Kr = /* @__PURE__ */ new Set(), Jr = {};
  function Na(t, e) {
    ln(t, e), ln(t + "Capture", e);
  }
  function ln(t, e) {
    for (Jr[t] = e, t = 0; t < e.length; t++)
      Kr.add(e[t]);
  }
  var l0 = RegExp(
    "^[:A-Z_a-z\\u00C0-\\u00D6\\u00D8-\\u00F6\\u00F8-\\u02FF\\u0370-\\u037D\\u037F-\\u1FFF\\u200C-\\u200D\\u2070-\\u218F\\u2C00-\\u2FEF\\u3001-\\uD7FF\\uF900-\\uFDCF\\uFDF0-\\uFFFD][:A-Z_a-z\\u00C0-\\u00D6\\u00D8-\\u00F6\\u00F8-\\u02FF\\u0370-\\u037D\\u037F-\\u1FFF\\u200C-\\u200D\\u2070-\\u218F\\u2C00-\\u2FEF\\u3001-\\uD7FF\\uF900-\\uFDCF\\uFDF0-\\uFFFD\\-.0-9\\u00B7\\u0300-\\u036F\\u203F-\\u2040]*$"
  ), kr = {}, Ir = {};
  function a0(t) {
    return Wa.call(Ir, t) ? !0 : Wa.call(kr, t) ? !1 : l0.test(t) ? Ir[t] = !0 : (kr[t] = !0, !1);
  }
  var At = !1;
  function Wr() {
    var t = At;
    return At = !1, t;
  }
  function cu(t, e, l) {
    if (a0(e))
      if (l === null) t.removeAttribute(e);
      else {
        switch (typeof l) {
          case "undefined":
          case "function":
          case "symbol":
            t.removeAttribute(e);
            return;
          case "boolean":
            var a = e.toLowerCase().slice(0, 5);
            if (a !== "data-" && a !== "aria-") {
              t.removeAttribute(e);
              return;
            }
        }
        t.setAttribute(e, l);
      }
  }
  function ou(t, e, l) {
    if (l === null) t.removeAttribute(e);
    else {
      switch (typeof l) {
        case "undefined":
        case "function":
        case "symbol":
        case "boolean":
          t.removeAttribute(e);
          return;
      }
      t.setAttribute(e, l);
    }
  }
  function Al(t, e, l, a) {
    if (a === null) t.removeAttribute(l);
    else {
      switch (typeof a) {
        case "undefined":
        case "function":
        case "symbol":
        case "boolean":
          t.removeAttribute(l);
          return;
      }
      t.setAttributeNS(e, l, a);
    }
  }
  function Ce(t) {
    switch (typeof t) {
      case "bigint":
      case "boolean":
      case "number":
      case "string":
      case "undefined":
        return t;
      case "object":
        return t;
      default:
        return "";
    }
  }
  function Fr(t) {
    var e = t.type;
    return (t = t.nodeName) && t.toLowerCase() === "input" && (e === "checkbox" || e === "radio");
  }
  function n0(t, e, l) {
    var a = Object.getOwnPropertyDescriptor(
      t.constructor.prototype,
      e
    );
    if (!t.hasOwnProperty(e) && typeof a < "u" && typeof a.get == "function" && typeof a.set == "function") {
      var n = a.get, i = a.set;
      return Object.defineProperty(t, e, {
        configurable: !0,
        get: function() {
          return n.call(this);
        },
        set: function(c) {
          l = "" + c, i.call(this, c);
        }
      }), Object.defineProperty(t, e, {
        enumerable: a.enumerable
      }), {
        getValue: function() {
          return l;
        },
        setValue: function(c) {
          l = "" + c;
        },
        stopTracking: function() {
          t._valueTracker = null, delete t[e];
        }
      };
    }
  }
  function Ys(t) {
    if (!t._valueTracker) {
      var e = Fr(t) ? "checked" : "value";
      t._valueTracker = n0(
        t,
        e,
        "" + t[e]
      );
    }
  }
  function $r(t) {
    if (!t) return !1;
    var e = t._valueTracker;
    if (!e) return !0;
    var l = e.getValue(), a = "";
    return t && (a = Fr(t) ? t.checked ? "true" : "false" : t.value), t = a, t !== l ? (e.setValue(t), !0) : !1;
  }
  var i0 = /[\n"\\]/g;
  function Qe(t) {
    return t.replace(
      i0,
      function(e) {
        return "\\" + e.charCodeAt(0).toString(16) + " ";
      }
    );
  }
  function Vs(t, e, l, a, n, i, c, r) {
    t.name = "", c != null && typeof c != "function" && typeof c != "symbol" && typeof c != "boolean" ? t.type = c : t.removeAttribute("type"), e != null ? c === "number" ? (e === 0 && t.value === "" || t.value != e) && (t.value = "" + Ce(e)) : t.value !== "" + Ce(e) && (t.value = "" + Ce(e)) : c !== "submit" && c !== "reset" || t.removeAttribute("value"), e != null ? c === "number" && t.value == e ? Qs(t, Ce(t.value)) : Qs(t, Ce(e)) : l != null ? Qs(t, Ce(l)) : a != null && t.removeAttribute("value"), n == null && i != null && (t.defaultChecked = !!i), n != null && (t.checked = n && typeof n != "function" && typeof n != "symbol"), r != null && typeof r != "function" && typeof r != "symbol" && typeof r != "boolean" ? t.name = "" + Ce(r) : t.removeAttribute("name");
  }
  function Pr(t, e, l, a, n, i, c, r) {
    if (i != null && typeof i != "function" && typeof i != "symbol" && typeof i != "boolean" && (t.type = i), e != null || l != null) {
      if (!(i !== "submit" && i !== "reset" || e != null)) {
        Ys(t);
        return;
      }
      l = l != null ? "" + Ce(l) : "", e = e != null ? "" + Ce(e) : l, r || e === t.value || (t.value = e), t.defaultValue = e;
    }
    a = a ?? n, a = typeof a != "function" && typeof a != "symbol" && !!a, t.checked = r ? t.checked : !!a, t.defaultChecked = !!a, c != null && typeof c != "function" && typeof c != "symbol" && typeof c != "boolean" && (t.name = c), Ys(t);
  }
  function Qs(t, e) {
    t.defaultValue !== "" + e && (t.defaultValue = "" + e);
  }
  function an(t, e, l, a) {
    if (t = t.options, e) {
      e = {};
      for (var n = 0; n < l.length; n++)
        e["$" + l[n]] = !0;
      for (l = 0; l < t.length; l++)
        n = e.hasOwnProperty("$" + t[l].value), t[l].selected !== n && (t[l].selected = n), n && a && (t[l].defaultSelected = !0);
    } else {
      for (l = "" + Ce(l), e = null, n = 0; n < t.length; n++) {
        if (t[n].value === l) {
          t[n].selected = !0, a && (t[n].defaultSelected = !0);
          return;
        }
        e !== null || t[n].disabled || (e = t[n]);
      }
      e !== null && (e.selected = !0);
    }
  }
  function tf(t, e, l) {
    if (e != null && (e = "" + Ce(e), e !== t.value && (t.value = e), l == null)) {
      t.defaultValue !== e && (t.defaultValue = e);
      return;
    }
    t.defaultValue = l != null ? "" + Ce(l) : "";
  }
  function ef(t, e, l, a) {
    if (e == null) {
      if (a != null) {
        if (l != null) throw Error(u(92));
        if (Nt(a)) {
          if (1 < a.length) throw Error(u(93));
          a = a[0];
        }
        l = a;
      }
      l == null && (l = ""), e = l;
    }
    l = Ce(e), t.defaultValue = l, a = t.textContent, a === l && a !== "" && a !== null && (t.value = a), Ys(t);
  }
  function nn(t, e) {
    if (e) {
      var l = t.firstChild;
      if (l && l === t.lastChild && l.nodeType === 3) {
        l.nodeValue = e;
        return;
      }
    }
    t.textContent = e;
  }
  var u0 = new Set(
    "animationIterationCount aspectRatio borderImageOutset borderImageSlice borderImageWidth boxFlex boxFlexGroup boxOrdinalGroup columnCount columns flex flexGrow flexPositive flexShrink flexNegative flexOrder gridArea gridRow gridRowEnd gridRowSpan gridRowStart gridColumn gridColumnEnd gridColumnSpan gridColumnStart fontWeight lineClamp lineHeight opacity order orphans scale tabSize widows zIndex zoom fillOpacity floodOpacity stopOpacity strokeDasharray strokeDashoffset strokeMiterlimit strokeOpacity strokeWidth MozAnimationIterationCount MozBoxFlex MozBoxFlexGroup MozLineClamp msAnimationIterationCount msFlex msZoom msFlexGrow msFlexNegative msFlexOrder msFlexPositive msFlexShrink msGridColumn msGridColumnSpan msGridRow msGridRowSpan WebkitAnimationIterationCount WebkitBoxFlex WebKitBoxFlexGroup WebkitBoxOrdinalGroup WebkitColumnCount WebkitColumns WebkitFlex WebkitFlexGrow WebkitFlexPositive WebkitFlexShrink WebkitLineClamp".split(
      " "
    )
  );
  function lf(t, e, l) {
    var a = e.indexOf("--") === 0;
    l == null || typeof l == "boolean" || l === "" ? a ? t.setProperty(e, "") : e === "float" ? t.cssFloat = "" : t[e] = "" : a ? t.setProperty(e, l) : typeof l != "number" || l === 0 || u0.has(e) ? e === "float" ? t.cssFloat = l : t[e] = ("" + l).trim() : t[e] = l + "px";
  }
  function af(t, e, l) {
    if (e != null && typeof e != "object")
      throw Error(u(62));
    if (t = t.style, l != null) {
      for (var a in l)
        !l.hasOwnProperty(a) || e != null && e.hasOwnProperty(a) || (a.indexOf("--") === 0 ? t.setProperty(a, "") : a === "float" ? t.cssFloat = "" : t[a] = "", At = !0);
      for (var n in e)
        a = e[n], e.hasOwnProperty(n) && l[n] !== a && (lf(t, n, a), At = !0);
    } else
      for (var i in e)
        e.hasOwnProperty(i) && lf(t, i, e[i]);
  }
  function Xs(t) {
    if (t.indexOf("-") === -1) return !1;
    switch (t) {
      case "annotation-xml":
      case "color-profile":
      case "font-face":
      case "font-face-src":
      case "font-face-uri":
      case "font-face-format":
      case "font-face-name":
      case "missing-glyph":
        return !1;
      default:
        return !0;
    }
  }
  var s0 = /* @__PURE__ */ new Map([
    ["acceptCharset", "accept-charset"],
    ["htmlFor", "for"],
    ["httpEquiv", "http-equiv"],
    ["crossOrigin", "crossorigin"],
    ["accentHeight", "accent-height"],
    ["alignmentBaseline", "alignment-baseline"],
    ["arabicForm", "arabic-form"],
    ["baselineShift", "baseline-shift"],
    ["capHeight", "cap-height"],
    ["clipPath", "clip-path"],
    ["clipRule", "clip-rule"],
    ["colorInterpolation", "color-interpolation"],
    ["colorInterpolationFilters", "color-interpolation-filters"],
    ["colorProfile", "color-profile"],
    ["colorRendering", "color-rendering"],
    ["dominantBaseline", "dominant-baseline"],
    ["enableBackground", "enable-background"],
    ["fillOpacity", "fill-opacity"],
    ["fillRule", "fill-rule"],
    ["floodColor", "flood-color"],
    ["floodOpacity", "flood-opacity"],
    ["fontFamily", "font-family"],
    ["fontSize", "font-size"],
    ["fontSizeAdjust", "font-size-adjust"],
    ["fontStretch", "font-stretch"],
    ["fontStyle", "font-style"],
    ["fontVariant", "font-variant"],
    ["fontWeight", "font-weight"],
    ["glyphName", "glyph-name"],
    ["glyphOrientationHorizontal", "glyph-orientation-horizontal"],
    ["glyphOrientationVertical", "glyph-orientation-vertical"],
    ["horizAdvX", "horiz-adv-x"],
    ["horizOriginX", "horiz-origin-x"],
    ["imageRendering", "image-rendering"],
    ["letterSpacing", "letter-spacing"],
    ["lightingColor", "lighting-color"],
    ["markerEnd", "marker-end"],
    ["markerMid", "marker-mid"],
    ["markerStart", "marker-start"],
    ["maskType", "mask-type"],
    ["overlinePosition", "overline-position"],
    ["overlineThickness", "overline-thickness"],
    ["paintOrder", "paint-order"],
    ["panose-1", "panose-1"],
    ["pointerEvents", "pointer-events"],
    ["renderingIntent", "rendering-intent"],
    ["shapeRendering", "shape-rendering"],
    ["stopColor", "stop-color"],
    ["stopOpacity", "stop-opacity"],
    ["strikethroughPosition", "strikethrough-position"],
    ["strikethroughThickness", "strikethrough-thickness"],
    ["strokeDasharray", "stroke-dasharray"],
    ["strokeDashoffset", "stroke-dashoffset"],
    ["strokeLinecap", "stroke-linecap"],
    ["strokeLinejoin", "stroke-linejoin"],
    ["strokeMiterlimit", "stroke-miterlimit"],
    ["strokeOpacity", "stroke-opacity"],
    ["strokeWidth", "stroke-width"],
    ["textAnchor", "text-anchor"],
    ["textDecoration", "text-decoration"],
    ["textRendering", "text-rendering"],
    ["transformOrigin", "transform-origin"],
    ["underlinePosition", "underline-position"],
    ["underlineThickness", "underline-thickness"],
    ["unicodeBidi", "unicode-bidi"],
    ["unicodeRange", "unicode-range"],
    ["unitsPerEm", "units-per-em"],
    ["vAlphabetic", "v-alphabetic"],
    ["vHanging", "v-hanging"],
    ["vIdeographic", "v-ideographic"],
    ["vMathematical", "v-mathematical"],
    ["vectorEffect", "vector-effect"],
    ["vertAdvY", "vert-adv-y"],
    ["vertOriginX", "vert-origin-x"],
    ["vertOriginY", "vert-origin-y"],
    ["wordSpacing", "word-spacing"],
    ["writingMode", "writing-mode"],
    ["xmlnsXlink", "xmlns:xlink"],
    ["xHeight", "x-height"]
  ]), c0 = /^[\u0000-\u001F ]*j[\r\n\t]*a[\r\n\t]*v[\r\n\t]*a[\r\n\t]*s[\r\n\t]*c[\r\n\t]*r[\r\n\t]*i[\r\n\t]*p[\r\n\t]*t[\r\n\t]*:/i;
  function ru(t) {
    return c0.test("" + t) ? "javascript:throw new Error('React has blocked a javascript: URL as a security precaution.')" : t;
  }
  function dl() {
  }
  var Zs = null;
  function Ks(t) {
    return t = t.target || t.srcElement || window, t.correspondingUseElement && (t = t.correspondingUseElement), t.nodeType === 3 ? t.parentNode : t;
  }
  var un = null, sn = null;
  function nf(t) {
    var e = tn(t);
    if (e && (t = e.stateNode)) {
      var l = t[xe] || null;
      t: switch (t = e.stateNode, e.type) {
        case "input":
          if (Vs(
            t,
            l.value,
            l.defaultValue,
            l.defaultValue,
            l.checked,
            l.defaultChecked,
            l.type,
            l.name
          ), e = l.name, l.type === "radio" && e != null) {
            for (l = t; l.parentNode; ) l = l.parentNode;
            for (l = l.querySelectorAll(
              'input[name="' + Qe(
                "" + e
              ) + '"][type="radio"]'
            ), e = 0; e < l.length; e++) {
              var a = l[e];
              if (a !== t && a.form === t.form) {
                var n = a[xe] || null;
                if (!n) throw Error(u(90));
                Vs(
                  a,
                  n.value,
                  n.defaultValue,
                  n.defaultValue,
                  n.checked,
                  n.defaultChecked,
                  n.type,
                  n.name
                );
              }
            }
            for (e = 0; e < l.length; e++)
              a = l[e], a.form === t.form && $r(a);
          }
          break t;
        case "textarea":
          tf(t, l.value, l.defaultValue);
          break t;
        case "select":
          e = l.value, e != null && an(t, !!l.multiple, e, !1);
      }
    }
  }
  var Js = !1;
  function uf(t, e, l) {
    if (Js) return t(e, l);
    Js = !0;
    try {
      var a = t(e);
      return a;
    } finally {
      if (Js = !1, (un !== null || sn !== null) && (rs(), un && (e = un, t = sn, sn = un = null, nf(e), t)))
        for (e = 0; e < t.length; e++) nf(t[e]);
    }
  }
  function ai(t, e) {
    var l = t.stateNode;
    if (l === null) return null;
    var a = l[xe] || null;
    if (a === null) return null;
    l = a[e];
    t: switch (e) {
      case "onClick":
      case "onClickCapture":
      case "onDoubleClick":
      case "onDoubleClickCapture":
      case "onMouseDown":
      case "onMouseDownCapture":
      case "onMouseMove":
      case "onMouseMoveCapture":
      case "onMouseUp":
      case "onMouseUpCapture":
      case "onMouseEnter":
        (a = !a.disabled) || (t = t.type, a = !(t === "button" || t === "input" || t === "select" || t === "textarea")), t = !a;
        break t;
      default:
        t = !1;
    }
    if (t) return null;
    if (l && typeof l != "function")
      throw Error(
        u(231, e, typeof l)
      );
    return l;
  }
  var Cl = !(typeof window > "u" || typeof window.document > "u" || typeof window.document.createElement > "u"), ks = !1;
  if (Cl)
    try {
      var ni = {};
      Object.defineProperty(ni, "passive", {
        get: function() {
          ks = !0;
        }
      }), window.addEventListener("test", ni, ni), window.removeEventListener("test", ni, ni);
    } catch {
      ks = !1;
    }
  var Wl = null, Is = null, fu = null;
  function sf() {
    if (fu) return fu;
    var t, e = Is, l = e.length, a, n = "value" in Wl ? Wl.value : Wl.textContent, i = n.length;
    for (t = 0; t < l && e[t] === n[t]; t++) ;
    var c = l - t;
    for (a = 1; a <= c && e[l - a] === n[i - a]; a++) ;
    return fu = n.slice(t, 1 < a ? 1 - a : void 0);
  }
  function du(t) {
    var e = t.keyCode;
    return "charCode" in t ? (t = t.charCode, t === 0 && e === 13 && (t = 13)) : t = e, t === 10 && (t = 13), 32 <= t || t === 13 ? t : 0;
  }
  function hu() {
    return !0;
  }
  function cf() {
    return !1;
  }
  function ye(t) {
    function e(l, a, n, i, c) {
      this._reactName = l, this._targetInst = n, this.type = a, this.nativeEvent = i, this.target = c, this.currentTarget = null;
      for (var r in t)
        t.hasOwnProperty(r) && (l = t[r], this[r] = l ? l(i) : i[r]);
      return this.isDefaultPrevented = (i.defaultPrevented != null ? i.defaultPrevented : i.returnValue === !1) ? hu : cf, this.isPropagationStopped = cf, this;
    }
    return Z(e.prototype, {
      preventDefault: function() {
        this.defaultPrevented = !0;
        var l = this.nativeEvent;
        l && (l.preventDefault ? l.preventDefault() : typeof l.returnValue != "unknown" && (l.returnValue = !1), this.isDefaultPrevented = hu);
      },
      stopPropagation: function() {
        var l = this.nativeEvent;
        l && (l.stopPropagation ? l.stopPropagation() : typeof l.cancelBubble != "unknown" && (l.cancelBubble = !0), this.isPropagationStopped = hu);
      },
      persist: function() {
      },
      isPersistent: hu
    }), e;
  }
  var Fl = {
    eventPhase: 0,
    bubbles: 0,
    cancelable: 0,
    timeStamp: function(t) {
      return t.timeStamp || Date.now();
    },
    defaultPrevented: 0,
    isTrusted: 0
  }, mu = ye(Fl), ii = Z({}, Fl, { view: 0, detail: 0 }), o0 = ye(ii), Ws, Fs, ui, gu = Z({}, ii, {
    screenX: 0,
    screenY: 0,
    clientX: 0,
    clientY: 0,
    pageX: 0,
    pageY: 0,
    ctrlKey: 0,
    shiftKey: 0,
    altKey: 0,
    metaKey: 0,
    getModifierState: Ps,
    button: 0,
    buttons: 0,
    relatedTarget: function(t) {
      return t.relatedTarget === void 0 ? t.fromElement === t.srcElement ? t.toElement : t.fromElement : t.relatedTarget;
    },
    movementX: function(t) {
      return "movementX" in t ? t.movementX : (t !== ui && (ui && t.type === "mousemove" ? (Ws = t.screenX - ui.screenX, Fs = t.screenY - ui.screenY) : Fs = Ws = 0, ui = t), Ws);
    },
    movementY: function(t) {
      return "movementY" in t ? t.movementY : Fs;
    }
  }), of = ye(gu), r0 = Z({}, gu, { dataTransfer: 0 }), f0 = ye(r0), d0 = Z({}, ii, { relatedTarget: 0 }), $s = ye(d0), h0 = Z({}, Fl, {
    animationName: 0,
    elapsedTime: 0,
    pseudoElement: 0
  }), m0 = ye(h0), g0 = Z({}, Fl, {
    clipboardData: function(t) {
      return "clipboardData" in t ? t.clipboardData : window.clipboardData;
    }
  }), v0 = ye(g0), y0 = Z({}, Fl, { data: 0 }), rf = ye(y0), p0 = {
    Esc: "Escape",
    Spacebar: " ",
    Left: "ArrowLeft",
    Up: "ArrowUp",
    Right: "ArrowRight",
    Down: "ArrowDown",
    Del: "Delete",
    Win: "OS",
    Menu: "ContextMenu",
    Apps: "ContextMenu",
    Scroll: "ScrollLock",
    MozPrintableKey: "Unidentified"
  }, S0 = {
    8: "Backspace",
    9: "Tab",
    12: "Clear",
    13: "Enter",
    16: "Shift",
    17: "Control",
    18: "Alt",
    19: "Pause",
    20: "CapsLock",
    27: "Escape",
    32: " ",
    33: "PageUp",
    34: "PageDown",
    35: "End",
    36: "Home",
    37: "ArrowLeft",
    38: "ArrowUp",
    39: "ArrowRight",
    40: "ArrowDown",
    45: "Insert",
    46: "Delete",
    112: "F1",
    113: "F2",
    114: "F3",
    115: "F4",
    116: "F5",
    117: "F6",
    118: "F7",
    119: "F8",
    120: "F9",
    121: "F10",
    122: "F11",
    123: "F12",
    144: "NumLock",
    145: "ScrollLock",
    224: "Meta"
  }, b0 = {
    Alt: "altKey",
    Control: "ctrlKey",
    Meta: "metaKey",
    Shift: "shiftKey"
  };
  function _0(t) {
    var e = this.nativeEvent;
    return e.getModifierState ? e.getModifierState(t) : (t = b0[t]) ? !!e[t] : !1;
  }
  function Ps() {
    return _0;
  }
  var E0 = Z({}, ii, {
    key: function(t) {
      if (t.key) {
        var e = p0[t.key] || t.key;
        if (e !== "Unidentified") return e;
      }
      return t.type === "keypress" ? (t = du(t), t === 13 ? "Enter" : String.fromCharCode(t)) : t.type === "keydown" || t.type === "keyup" ? S0[t.keyCode] || "Unidentified" : "";
    },
    code: 0,
    location: 0,
    ctrlKey: 0,
    shiftKey: 0,
    altKey: 0,
    metaKey: 0,
    repeat: 0,
    locale: 0,
    getModifierState: Ps,
    charCode: function(t) {
      return t.type === "keypress" ? du(t) : 0;
    },
    keyCode: function(t) {
      return t.type === "keydown" || t.type === "keyup" ? t.keyCode : 0;
    },
    which: function(t) {
      return t.type === "keypress" ? du(t) : t.type === "keydown" || t.type === "keyup" ? t.keyCode : 0;
    }
  }), x0 = ye(E0), z0 = Z({}, gu, {
    pointerId: 0,
    width: 0,
    height: 0,
    pressure: 0,
    tangentialPressure: 0,
    tiltX: 0,
    tiltY: 0,
    twist: 0,
    pointerType: 0,
    isPrimary: 0
  }), ff = ye(z0), T0 = Z({}, Fl, { submitter: 0 }), O0 = ye(T0), N0 = Z({}, ii, {
    touches: 0,
    targetTouches: 0,
    changedTouches: 0,
    altKey: 0,
    metaKey: 0,
    ctrlKey: 0,
    shiftKey: 0,
    getModifierState: Ps
  }), j0 = ye(N0), M0 = Z({}, Fl, {
    propertyName: 0,
    elapsedTime: 0,
    pseudoElement: 0
  }), A0 = ye(M0), C0 = Z({}, gu, {
    deltaX: function(t) {
      return "deltaX" in t ? t.deltaX : "wheelDeltaX" in t ? -t.wheelDeltaX : 0;
    },
    deltaY: function(t) {
      return "deltaY" in t ? t.deltaY : "wheelDeltaY" in t ? -t.wheelDeltaY : "wheelDelta" in t ? -t.wheelDelta : 0;
    },
    deltaZ: 0,
    deltaMode: 0
  }), D0 = ye(C0), R0 = Z({}, Fl, {
    newState: 0,
    oldState: 0,
    source: 0
  }), U0 = ye(R0), H0 = [9, 13, 27, 32], tc = Cl && "CompositionEvent" in window, si = null;
  Cl && "documentMode" in document && (si = document.documentMode);
  var w0 = Cl && "TextEvent" in window && !si, df = Cl && (!tc || si && 8 < si && 11 >= si), hf = " ", mf = !1;
  function gf(t, e) {
    switch (t) {
      case "keyup":
        return H0.indexOf(e.keyCode) !== -1;
      case "keydown":
        return e.keyCode !== 229;
      case "keypress":
      case "mousedown":
      case "focusout":
        return !0;
      default:
        return !1;
    }
  }
  function vf(t) {
    return t = t.detail, typeof t == "object" && "data" in t ? t.data : null;
  }
  var cn = !1;
  function q0(t, e) {
    switch (t) {
      case "compositionend":
        return vf(e);
      case "keypress":
        return e.which !== 32 ? null : (mf = !0, hf);
      case "textInput":
        return t = e.data, t === hf && mf ? null : t;
      default:
        return null;
    }
  }
  function B0(t, e) {
    if (cn)
      return t === "compositionend" || !tc && gf(t, e) ? (t = sf(), fu = Is = Wl = null, cn = !1, t) : null;
    switch (t) {
      case "paste":
        return null;
      case "keypress":
        if (!(e.ctrlKey || e.altKey || e.metaKey) || e.ctrlKey && e.altKey) {
          if (e.char && 1 < e.char.length)
            return e.char;
          if (e.which) return String.fromCharCode(e.which);
        }
        return null;
      case "compositionend":
        return df && e.locale !== "ko" ? null : e.data;
      default:
        return null;
    }
  }
  var L0 = {
    color: !0,
    date: !0,
    datetime: !0,
    "datetime-local": !0,
    email: !0,
    month: !0,
    number: !0,
    password: !0,
    range: !0,
    search: !0,
    tel: !0,
    text: !0,
    time: !0,
    url: !0,
    week: !0
  };
  function yf(t) {
    var e = t && t.nodeName && t.nodeName.toLowerCase();
    return e === "input" ? !!L0[t.type] : e === "textarea";
  }
  function pf(t, e, l, a) {
    un ? sn ? sn.push(a) : sn = [a] : un = a, e = vs(e, "onChange"), 0 < e.length && (l = new mu(
      "onChange",
      "change",
      null,
      l,
      a
    ), t.push({ event: l, listeners: e }));
  }
  var ci = null, oi = null;
  function G0(t) {
    im(t, 0);
  }
  function vu(t) {
    var e = li(t);
    if ($r(e)) return t;
  }
  function Sf(t, e) {
    if (t === "change") return e;
  }
  var bf = !1;
  if (Cl) {
    var ec;
    if (Cl) {
      var lc = "oninput" in document;
      if (!lc) {
        var _f = document.createElement("div");
        _f.setAttribute("oninput", "return;"), lc = typeof _f.oninput == "function";
      }
      ec = lc;
    } else ec = !1;
    bf = ec && (!document.documentMode || 9 < document.documentMode);
  }
  function Ef() {
    ci && (ci.detachEvent("onpropertychange", xf), oi = ci = null);
  }
  function xf(t) {
    if (t.propertyName === "value" && vu(oi)) {
      var e = [];
      pf(
        e,
        oi,
        t,
        Ks(t)
      ), uf(G0, e);
    }
  }
  function Y0(t, e, l) {
    t === "focusin" ? (Ef(), ci = e, oi = l, ci.attachEvent("onpropertychange", xf)) : t === "focusout" && Ef();
  }
  function V0(t) {
    if (t === "selectionchange" || t === "keyup" || t === "keydown")
      return vu(oi);
  }
  function Q0(t, e) {
    if (t === "click") return vu(e);
  }
  function X0(t, e) {
    if (t === "input" || t === "change")
      return vu(e);
  }
  function Z0(t, e) {
    return t === e && (t !== 0 || 1 / t === 1 / e) || t !== t && e !== e;
  }
  var De = typeof Object.is == "function" ? Object.is : Z0;
  function ri(t, e) {
    if (De(t, e)) return !0;
    if (typeof t != "object" || t === null || typeof e != "object" || e === null)
      return !1;
    var l = Object.keys(t), a = Object.keys(e);
    if (l.length !== a.length) return !1;
    for (a = 0; a < l.length; a++) {
      var n = l[a];
      if (!Wa.call(e, n) || !De(t[n], e[n]))
        return !1;
    }
    return !0;
  }
  function ac(t) {
    if (t = t || (typeof document < "u" ? document : void 0), typeof t > "u") return null;
    try {
      return t.activeElement || t.body;
    } catch {
      return t.body;
    }
  }
  function zf(t) {
    for (; t && t.firstChild; ) t = t.firstChild;
    return t;
  }
  function Tf(t, e) {
    var l = zf(t);
    t = 0;
    for (var a; l; ) {
      if (l.nodeType === 3) {
        if (a = t + l.textContent.length, t <= e && a >= e)
          return { node: l, offset: e - t };
        t = a;
      }
      t: {
        for (; l; ) {
          if (l.nextSibling) {
            l = l.nextSibling;
            break t;
          }
          l = l.parentNode;
        }
        l = void 0;
      }
      l = zf(l);
    }
  }
  function Of(t, e) {
    return t && e ? t === e ? !0 : t && t.nodeType === 3 ? !1 : e && e.nodeType === 3 ? Of(t, e.parentNode) : "contains" in t ? t.contains(e) : t.compareDocumentPosition ? !!(t.compareDocumentPosition(e) & 16) : !1 : !1;
  }
  function Nf(t) {
    t = t != null && t.ownerDocument != null && t.ownerDocument.defaultView != null ? t.ownerDocument.defaultView : window;
    for (var e = ac(t.document); e instanceof t.HTMLIFrameElement; ) {
      try {
        var l = typeof e.contentWindow.location.href == "string";
      } catch {
        l = !1;
      }
      if (l) t = e.contentWindow;
      else break;
      e = ac(t.document);
    }
    return e;
  }
  function nc(t) {
    var e = t && t.nodeName && t.nodeName.toLowerCase();
    return e && (e === "input" && (t.type === "text" || t.type === "search" || t.type === "tel" || t.type === "url" || t.type === "password") || e === "textarea" || t.contentEditable === "true");
  }
  var K0 = Cl && "documentMode" in document && 11 >= document.documentMode, on = null, ic = null, fi = null, uc = !1;
  function jf(t, e, l) {
    var a = l.window === l ? l.document : l.nodeType === 9 ? l : l.ownerDocument;
    uc || on == null || on !== ac(a) || (a = on, "selectionStart" in a && nc(a) ? a = { start: a.selectionStart, end: a.selectionEnd } : (a = (a.ownerDocument && a.ownerDocument.defaultView || window).getSelection(), a = {
      anchorNode: a.anchorNode,
      anchorOffset: a.anchorOffset,
      focusNode: a.focusNode,
      focusOffset: a.focusOffset
    }), fi && ri(fi, a) || (fi = a, a = vs(ic, "onSelect"), 0 < a.length && (e = new mu(
      "onSelect",
      "select",
      null,
      e,
      l
    ), t.push({ event: e, listeners: a }), e.target = on)));
  }
  function ja(t, e) {
    var l = {};
    return l[t.toLowerCase()] = e.toLowerCase(), l["Webkit" + t] = "webkit" + e, l["Moz" + t] = "moz" + e, l;
  }
  var rn = {
    animationend: ja("Animation", "AnimationEnd"),
    animationiteration: ja("Animation", "AnimationIteration"),
    animationstart: ja("Animation", "AnimationStart"),
    transitionrun: ja("Transition", "TransitionRun"),
    transitionstart: ja("Transition", "TransitionStart"),
    transitioncancel: ja("Transition", "TransitionCancel"),
    transitionend: ja("Transition", "TransitionEnd")
  }, sc = {}, Mf = {};
  Cl && (Mf = document.createElement("div").style, "AnimationEvent" in window || (delete rn.animationend.animation, delete rn.animationiteration.animation, delete rn.animationstart.animation), "TransitionEvent" in window || delete rn.transitionend.transition);
  function Ma(t) {
    if (sc[t]) return sc[t];
    if (!rn[t]) return t;
    var e = rn[t], l;
    for (l in e)
      if (e.hasOwnProperty(l) && l in Mf)
        return sc[t] = e[l];
    return t;
  }
  var Af = Ma("animationend"), Cf = Ma("animationiteration"), Df = Ma("animationstart"), J0 = Ma("transitionrun"), k0 = Ma("transitionstart"), I0 = Ma("transitioncancel"), Rf = Ma("transitionend"), Uf = /* @__PURE__ */ new Map(), cc = "abort auxClick beforeToggle cancel canPlay canPlayThrough click close contextMenu copy cut drag dragEnd dragEnter dragExit dragLeave dragOver dragStart drop durationChange emptied encrypted ended error fullscreenChange fullscreenError gotPointerCapture input invalid keyDown keyPress keyUp load loadedData loadedMetadata loadStart lostPointerCapture mouseDown mouseMove mouseOut mouseOver mouseUp paste pause play playing pointerCancel pointerDown pointerMove pointerOut pointerOver pointerUp progress rateChange reset resize seeked seeking stalled submit suspend timeUpdate touchCancel touchEnd touchStart volumeChange scroll toggle touchMove waiting wheel".split(
    " "
  );
  cc.push("scrollEnd");
  function al(t, e) {
    Uf.set(t, e), Na(e, [t]);
  }
  var W0 = 0;
  function Dl(t, e) {
    if (t.name != null && t.name !== "auto") return t.name;
    if (e.autoName !== null) return e.autoName;
    t = sl.identifierPrefix;
    var l = W0++;
    return t = "_" + t + "t_" + l.toString(32) + "_", e.autoName = t;
  }
  function Hf(t) {
    if (t == null || typeof t == "string")
      return t;
    var e = null, l = An;
    if (l !== null)
      for (var a = 0; a < l.length; a++) {
        var n = t[l[a]];
        if (n != null) {
          if (n === "none") return "none";
          e = e == null ? n : e + (" " + n);
        }
      }
    return e ?? t.default;
  }
  function Rl(t, e) {
    return t = Hf(t), e = Hf(e), e == null ? t === "auto" ? null : t : e === "auto" ? null : e;
  }
  var yu = typeof reportError == "function" ? reportError : function(t) {
    if (typeof window == "object" && typeof window.ErrorEvent == "function") {
      var e = new window.ErrorEvent("error", {
        bubbles: !0,
        cancelable: !0,
        message: typeof t == "object" && t !== null && typeof t.message == "string" ? String(t.message) : String(t),
        error: t
      });
      if (!window.dispatchEvent(e)) return;
    } else if (typeof process == "object" && typeof process.emit == "function") {
      process.emit("uncaughtException", t);
      return;
    }
    console.error(t);
  }, Xe = [], fn = 0, oc = 0;
  function pu() {
    for (var t = fn, e = oc = fn = 0; e < t; ) {
      var l = Xe[e];
      Xe[e++] = null;
      var a = Xe[e];
      Xe[e++] = null;
      var n = Xe[e];
      Xe[e++] = null;
      var i = Xe[e];
      if (Xe[e++] = null, a !== null && n !== null) {
        var c = a.pending;
        c === null ? n.next = n : (n.next = c.next, c.next = n), a.pending = n;
      }
      i !== 0 && wf(l, n, i);
    }
  }
  function Su(t, e, l, a) {
    Xe[fn++] = t, Xe[fn++] = e, Xe[fn++] = l, Xe[fn++] = a, oc |= a, t.lanes |= a, t = t.alternate, t !== null && (t.lanes |= a);
  }
  function rc(t, e, l, a) {
    return Su(t, e, l, a), bu(t);
  }
  function Aa(t, e) {
    return Su(t, null, null, e), bu(t);
  }
  function wf(t, e, l) {
    t.lanes |= l;
    var a = t.alternate;
    a !== null && (a.lanes |= l);
    for (var n = !1, i = t.return; i !== null; )
      i.childLanes |= l, a = i.alternate, a !== null && (a.childLanes |= l), i.tag === 22 && (t = i.stateNode, t === null || t._visibility & 1 || (n = !0)), t = i, i = i.return;
    return t.tag === 3 ? (i = t.stateNode, n && e !== null && (n = 31 - Pt(l), t = i.hiddenUpdates, a = t[n], a === null ? t[n] = [e] : a.push(e), e.lane = l | 536870912), i) : null;
  }
  function bu(t) {
    if (50 < Ri)
      throw Ri = 0, os = null, Error(u(185));
    for (var e = t.return; e !== null; )
      t = e, e = t.return;
    return t.tag === 3 ? t.stateNode : null;
  }
  var dn = {};
  function F0(t, e, l, a) {
    this.tag = t, this.key = l, this.sibling = this.child = this.return = this.stateNode = this.type = this.elementType = null, this.index = 0, this.refCleanup = this.ref = null, this.pendingProps = e, this.dependencies = this.memoizedState = this.updateQueue = this.memoizedProps = null, this.mode = a, this.subtreeFlags = this.flags = 0, this.deletions = null, this.childLanes = this.lanes = 0, this.alternate = null;
  }
  function ze(t, e, l, a) {
    return new F0(t, e, l, a);
  }
  function fc(t) {
    return t = t.prototype, !(!t || !t.isReactComponent);
  }
  function Ul(t, e) {
    var l = t.alternate;
    return l === null ? (l = ze(
      t.tag,
      e,
      t.key,
      t.mode
    ), l.elementType = t.elementType, l.type = t.type, l.stateNode = t.stateNode, l.alternate = t, t.alternate = l) : (l.pendingProps = e, l.type = t.type, l.flags = 0, l.subtreeFlags = 0, l.deletions = null), l.flags = t.flags & 1206910976, l.childLanes = t.childLanes, l.lanes = t.lanes, l.child = t.child, l.memoizedProps = t.memoizedProps, l.memoizedState = t.memoizedState, l.updateQueue = t.updateQueue, e = t.dependencies, l.dependencies = e === null ? null : { lanes: e.lanes, firstContext: e.firstContext }, l.sibling = t.sibling, l.index = t.index, l.ref = t.ref, l.refCleanup = t.refCleanup, l;
  }
  function qf(t, e) {
    t.flags &= 1206910978;
    var l = t.alternate;
    return l === null ? (t.childLanes = 0, t.lanes = e, t.child = null, t.subtreeFlags = 0, t.memoizedProps = null, t.memoizedState = null, t.updateQueue = null, t.dependencies = null, t.stateNode = null) : (t.childLanes = l.childLanes, t.lanes = l.lanes, t.child = l.child, t.subtreeFlags = 0, t.deletions = null, t.memoizedProps = l.memoizedProps, t.memoizedState = l.memoizedState, t.updateQueue = l.updateQueue, t.type = l.type, e = l.dependencies, t.dependencies = e === null ? null : {
      lanes: e.lanes,
      firstContext: e.firstContext
    }), t;
  }
  function _u(t, e, l, a, n, i) {
    var c = 0;
    if (a = t, typeof a == "function") fc(a) && (c = 1);
    else if (typeof a == "string")
      c = Ty(
        t,
        l,
        ee.current
      ) ? 26 : t === "html" || t === "head" || t === "body" ? 27 : 5;
    else
      t: switch (a) {
        case ue:
          return t = ze(31, l, e, n), t.elementType = ue, t.lanes = i, t;
        case Ct:
          return Ca(l.children, n, i, e);
        case ct:
          c = 8, n |= 24;
          break;
        case rt:
          return t = ze(12, l, e, n | 2), t.elementType = rt, t.lanes = i, t;
        case I:
          return t = ze(13, l, e, n), t.elementType = I, t.lanes = i, t;
        case P:
          return t = ze(19, l, e, n), t.elementType = P, t.lanes = i, t;
        case _e:
        case S:
          return t = n | 32, t = ze(30, l, e, t), t.elementType = S, t.lanes = i, t.stateNode = {
            autoName: null,
            paired: null,
            clones: null,
            ref: null
          }, t;
        default:
          if (typeof a == "object" && a !== null)
            switch (a.$$typeof) {
              case $:
                c = 10;
                break t;
              case Q:
                c = 9;
                break t;
              case Y:
                c = 11;
                break t;
              case yt:
                c = 14;
                break t;
              case mt:
                c = 16, a = null;
                break t;
            }
          c = 29, l = Error(
            u(130, t === null ? "null" : typeof t, "")
          ), a = null;
      }
    return e = ze(c, l, e, n), e.elementType = t, e.type = a, e.lanes = i, e;
  }
  function Ca(t, e, l, a) {
    return t = ze(7, t, a, e), t.lanes = l, t;
  }
  function dc(t, e, l) {
    return t = ze(6, t, null, e), t.lanes = l, t;
  }
  function Bf(t) {
    var e = ze(18, null, null, 0);
    return e.stateNode = t, e;
  }
  function hc(t, e, l) {
    return e = ze(
      4,
      t.children !== null ? t.children : [],
      t.key,
      e
    ), e.lanes = l, e.stateNode = {
      containerInfo: t.containerInfo,
      pendingChildren: null,
      implementation: t.implementation
    }, e;
  }
  var Lf = /* @__PURE__ */ new WeakMap();
  function Ze(t, e) {
    if (typeof t == "object" && t !== null) {
      var l = Lf.get(t);
      return l !== void 0 ? l : (e = {
        value: t,
        source: e,
        stack: Pn(e)
      }, Lf.set(t, e), e);
    }
    return {
      value: t,
      source: e,
      stack: Pn(e)
    };
  }
  var hn = [], mn = 0, Eu = null, di = 0, Ke = [], Je = 0, $l = null, hl = 1, ml = "";
  function Hl(t, e) {
    hn[mn++] = di, hn[mn++] = Eu, Eu = t, di = e;
  }
  function Gf(t, e, l) {
    Ke[Je++] = hl, Ke[Je++] = ml, Ke[Je++] = $l, $l = t;
    var a = hl;
    t = ml;
    var n = 32 - Pt(a) - 1;
    a &= ~(1 << n), l += 1;
    var i = 32 - Pt(e) + n;
    if (30 < i) {
      var c = n - n % 5;
      i = (a & (1 << c) - 1).toString(32), a >>= c, n -= c, hl = 1 << 32 - Pt(e) + n | l << n | a, ml = i + t;
    } else
      hl = 1 << i | l << n | a, ml = t;
  }
  function xu(t) {
    t.return !== null && (Hl(t, 1), Gf(t, 1, 0));
  }
  function mc(t) {
    for (; t === Eu; )
      Eu = hn[--mn], hn[mn] = null, di = hn[--mn], hn[mn] = null;
    for (; t === $l; )
      $l = Ke[--Je], Ke[Je] = null, ml = Ke[--Je], Ke[Je] = null, hl = Ke[--Je], Ke[Je] = null;
  }
  function Yf(t, e) {
    Ke[Je++] = hl, Ke[Je++] = ml, Ke[Je++] = $l, hl = e.id, ml = e.overflow, $l = t;
  }
  var ae = null, Lt = null, St = !1, Pl = null, ke = !1, gc = Error(u(519));
  function ta(t) {
    var e = Error(
      u(
        418,
        1 < arguments.length && arguments[1] !== void 0 && arguments[1] ? "text" : "HTML",
        ""
      )
    );
    throw hi(Ze(e, t)), gc;
  }
  function Vf(t) {
    var e = t.stateNode, l = t.type, a = t.memoizedProps;
    switch (e[ce] = t, e[xe] = a, l) {
      case "dialog":
        Et("cancel", e), Et("close", e);
        break;
      case "iframe":
      case "object":
      case "embed":
        Et("load", e);
        break;
      case "video":
      case "audio":
        for (l = 0; l < Hi.length; l++)
          Et(Hi[l], e);
        break;
      case "source":
        Et("error", e);
        break;
      case "img":
      case "image":
      case "link":
        Et("error", e), Et("load", e);
        break;
      case "details":
        Et("toggle", e);
        break;
      case "input":
        Et("invalid", e), Pr(
          e,
          a.value,
          a.defaultValue,
          a.checked,
          a.defaultChecked,
          a.type,
          a.name,
          !0
        );
        break;
      case "select":
        Et("invalid", e);
        break;
      case "textarea":
        Et("invalid", e), ef(e, a.value, a.defaultValue, a.children);
    }
    l = a.children, typeof l != "string" && typeof l != "number" && typeof l != "bigint" || e.textContent === "" + l || a.suppressHydrationWarning === !0 || om(e.textContent, l) ? (a.popover != null && (Et("beforetoggle", e), Et("toggle", e)), a.onScroll != null && Et("scroll", e), a.onScrollEnd != null && Et("scrollend", e), a.onClick != null && (e.onclick = dl), e = !0) : e = !1, e || ta(t, !0);
  }
  function zu(t) {
    for (ae = t.return; ae; )
      switch (ae.tag) {
        case 5:
        case 31:
        case 13:
          ke = !1;
          return;
        case 27:
        case 3:
          ke = !0;
          return;
        default:
          ae = ae.return;
      }
  }
  function gn(t) {
    if (t !== ae) return !1;
    if (!St) return zu(t), St = !0, !1;
    var e = t.tag, l;
    if ((l = e !== 3 && e !== 27) && ((l = e === 5) && (l = t.type, l = !(l !== "form" && l !== "button") || Ko(t.type, t.memoizedProps)), l = !l), l && Lt && ta(t), zu(t), e === 13) {
      if (t = t.memoizedState, t = t !== null ? t.dehydrated : null, !t) throw Error(u(317));
      Lt = jm(t);
    } else if (e === 31) {
      if (t = t.memoizedState, t = t !== null ? t.dehydrated : null, !t) throw Error(u(317));
      Lt = jm(t);
    } else
      e === 27 ? (e = Lt, va(t.type) ? (t = er, er = null, Lt = t) : Lt = e) : Lt = ae ? We(t.stateNode.nextSibling) : null;
    return !0;
  }
  function Da() {
    Lt = ae = null, St = !1;
  }
  function vc() {
    var t = Pl;
    return t !== null && (Ne === null ? Ne = t : Ne.push.apply(
      Ne,
      t
    ), Pl = null), t;
  }
  function hi(t) {
    Pl === null ? Pl = [t] : Pl.push(t);
  }
  var yc = Ge(null), Ra = null, wl = null;
  function ea(t, e, l) {
    pt(yc, e._currentValue), e._currentValue = l;
  }
  function ql(t) {
    t._currentValue = yc.current, $t(yc);
  }
  function Tu(t, e, l) {
    for (; t !== null; ) {
      var a = t.alternate;
      if ((t.childLanes & e) !== e ? (t.childLanes |= e, a !== null && (a.childLanes |= e)) : a !== null && (a.childLanes & e) !== e && (a.childLanes |= e), t === l) break;
      t = t.return;
    }
  }
  function pc(t, e, l, a) {
    var n = t.child;
    for (n !== null && (n.return = t); n !== null; ) {
      var i = n.dependencies;
      if (i !== null) {
        var c = n.child;
        i = i.firstContext;
        t: for (; i !== null; ) {
          var r = i;
          i = n;
          for (var v = 0; v < e.length; v++)
            if (r.context === e[v]) {
              i.lanes |= l, r = i.alternate, r !== null && (r.lanes |= l), Tu(
                i.return,
                l,
                t
              ), a || (c = null);
              break t;
            }
          i = r.next;
        }
      } else if (n.tag === 18) {
        if (c = n.return, c === null) throw Error(u(341));
        c.lanes |= l, i = c.alternate, i !== null && (i.lanes |= l), Tu(c, l, t), c = null;
      } else
        n.tag === 13 && n.memoizedState !== null && n.memoizedState.dehydrated === null ? (n.lanes |= l, c = n.alternate, c !== null && (c.lanes |= l), Tu(
          n.return,
          l,
          t
        ), c = n.child, c = c !== null ? c.sibling : null) : c = n.child;
      if (c !== null) c.return = n;
      else
        for (c = n; c !== null; ) {
          if (c === t) {
            c = null;
            break;
          }
          if (n = c.sibling, n !== null) {
            n.return = c.return, c = n;
            break;
          }
          c = c.return;
        }
      n = c;
    }
  }
  function Ua(t, e, l, a) {
    t = null;
    for (var n = e, i = !1; n !== null; ) {
      if (!i) {
        if ((n.flags & 524288) !== 0) i = !0;
        else if ((n.flags & 262144) !== 0) break;
      }
      if (n.tag === 10) {
        var c = n.alternate;
        if (c === null) throw Error(u(387));
        if (c = c.memoizedProps, c !== null) {
          var r = n.type;
          De(n.pendingProps.value, c.value) || (t !== null ? t.push(r) : t = [r]);
        }
      } else if (n === Tt.current) {
        if (c = n.alternate, c === null) throw Error(u(387));
        c.memoizedState.memoizedState !== n.memoizedState.memoizedState && (t !== null ? t.push(Gn) : t = [Gn]);
      }
      n = n.return;
    }
    return t !== null && pc(
      e,
      t,
      l,
      a
    ), e.flags |= 262144, t !== null;
  }
  function Ou(t) {
    for (t = t.firstContext; t !== null; ) {
      if (!De(
        t.context._currentValue,
        t.memoizedValue
      ))
        return !0;
      t = t.next;
    }
    return !1;
  }
  function Ha(t) {
    Ra = t, wl = null, t = t.dependencies, t !== null && (t.firstContext = null);
  }
  function oe(t) {
    return Qf(Ra, t);
  }
  function Nu(t, e) {
    return Ra === null && Ha(t), Qf(t, e);
  }
  function Qf(t, e) {
    var l = e._currentValue;
    if (e = { context: e, memoizedValue: l, next: null }, wl === null) {
      if (t === null) throw Error(u(308));
      wl = e, t.dependencies = { lanes: 0, firstContext: e }, t.flags |= 524288;
    } else wl = wl.next = e;
    return l;
  }
  var $0 = typeof AbortController < "u" ? AbortController : function() {
    var t = [], e = this.signal = {
      aborted: !1,
      addEventListener: function(l, a) {
        t.push(a);
      }
    };
    this.abort = function() {
      e.aborted = !0, t.forEach(function(l) {
        return l();
      });
    };
  }, P0 = o.unstable_scheduleCallback, tv = o.unstable_NormalPriority, kt = {
    $$typeof: $,
    Consumer: null,
    Provider: null,
    _currentValue: null,
    _currentValue2: null,
    _threadCount: 0
  };
  function Sc() {
    return {
      controller: new $0(),
      data: /* @__PURE__ */ new Map(),
      refCount: 0
    };
  }
  function mi(t) {
    t.refCount--, t.refCount === 0 && P0(tv, function() {
      t.controller.abort();
    });
  }
  function Xf(t, e) {
    if ((t.pendingLanes & 4194048) !== 0) {
      var l = t.transitionTypes;
      for (l === null && (l = t.transitionTypes = []), t = 0; t < e.length; t++) {
        var a = e[t];
        l.indexOf(a) === -1 && l.push(a);
      }
    }
  }
  var gi = null;
  function ev(t) {
    var e = t.transitionTypes;
    return t.transitionTypes = null, e;
  }
  var vi = null, bc = 0, wa = 0, vn = null;
  function lv(t, e) {
    if (vi === null) {
      var l = vi = [];
      bc = 0, wa = qo(), vn = {
        status: "pending",
        value: void 0,
        then: function(a) {
          l.push(a);
        }
      };
    }
    return bc++, e.then(Zf, Zf), e;
  }
  function Zf() {
    if (--bc === 0 && (gi = null, vi !== null)) {
      vn !== null && (vn.status = "fulfilled");
      var t = vi;
      vi = null, wa = 0, vn = null;
      for (var e = 0; e < t.length; e++) (0, t[e])();
    }
  }
  function av(t, e) {
    var l = [], a = {
      status: "pending",
      value: null,
      reason: null,
      then: function(n) {
        l.push(n);
      }
    };
    return t.then(
      function() {
        a.status = "fulfilled", a.value = e;
        for (var n = 0; n < l.length; n++) (0, l[n])(e);
      },
      function(n) {
        for (a.status = "rejected", a.reason = n, n = 0; n < l.length; n++)
          (0, l[n])(void 0);
      }
    ), a;
  }
  var Kf = et.S;
  et.S = function(t, e) {
    if (Bh = ve(), typeof e == "object" && e !== null && typeof e.then == "function" && lv(t, e), gi !== null)
      for (var l = Un; l !== null; )
        Xf(l, gi), l = l.next;
    if (l = t.types, l !== null) {
      for (var a = Un; a !== null; )
        Xf(a, l), a = a.next;
      if (wa !== 0) {
        a = gi, a === null && (a = gi = []);
        for (var n = 0; n < l.length; n++) {
          var i = l[n];
          a.indexOf(i) === -1 && a.push(i);
        }
      }
    }
    Kf !== null && Kf(t, e);
  };
  var qa = Ge(null);
  function _c() {
    var t = qa.current;
    return t !== null ? t : Bt.pooledCache;
  }
  function ju(t, e) {
    e === null ? pt(qa, qa.current) : pt(qa, e.pool);
  }
  function Jf() {
    var t = _c();
    return t === null ? null : { parent: kt._currentValue, pool: t };
  }
  var yn = Error(u(460)), Ec = Error(u(474)), Mu = Error(u(542)), Au = { then: function() {
  } };
  function kf(t) {
    return t = t.status, t === "fulfilled" || t === "rejected";
  }
  function If(t, e, l) {
    switch (l = t[l], l === void 0 ? t.push(e) : l !== e && (e.then(dl, dl), e = l), e.status) {
      case "fulfilled":
        return e.value;
      case "rejected":
        throw t = e.reason, Ff(t), t === void 0 && !("reason" in e) ? Error(u(600)) : t;
      default:
        if (typeof e.status == "string") e.then(dl, dl);
        else {
          if (t = Bt, t !== null && 100 < t.shellSuspendCounter)
            throw Error(u(482));
          t = e, t.status = "pending", t.then(
            function(a) {
              if (e.status === "pending") {
                var n = e;
                n.status = "fulfilled", n.value = a;
              }
            },
            function(a) {
              if (e.status === "pending") {
                var n = e;
                n.status = "rejected", n.reason = a;
              }
            }
          );
        }
        switch (e.status) {
          case "fulfilled":
            return e.value;
          case "rejected":
            throw t = e.reason, Ff(t), t;
        }
        throw La = e, yn;
    }
  }
  function Ba(t) {
    try {
      var e = t._init;
      return e(t._payload);
    } catch (l) {
      throw l !== null && typeof l == "object" && typeof l.then == "function" ? (La = l, yn) : l;
    }
  }
  var La = null;
  function Wf() {
    if (La === null) throw Error(u(459));
    var t = La;
    return La = null, t;
  }
  function Ff(t) {
    if (t === yn || t === Mu)
      throw Error(u(483));
  }
  var pn = null, yi = 0;
  function Cu(t) {
    var e = yi;
    return yi += 1, pn === null && (pn = []), If(pn, t, e);
  }
  function la(t, e) {
    e = e.props.ref, t.ref = e !== void 0 ? e : null;
  }
  function Du(t, e) {
    throw e.$$typeof === at ? Error(u(525)) : (t = Object.prototype.toString.call(e), Error(
      u(
        31,
        t === "[object Object]" ? "object with keys {" + Object.keys(e).join(", ") + "}" : t
      )
    ));
  }
  function $f(t) {
    function e(x, b) {
      if (t) {
        var O = x.deletions;
        O === null ? (x.deletions = [b], x.flags |= 16) : O.push(b);
      }
    }
    function l(x, b) {
      if (!t) return null;
      for (; b !== null; )
        e(x, b), b = b.sibling;
      return null;
    }
    function a(x) {
      for (var b = /* @__PURE__ */ new Map(); x !== null; )
        x.key === null ? b.set(x.index, x) : b.set(x.key, x), x = x.sibling;
      return b;
    }
    function n(x, b) {
      return x = Ul(x, b), x.index = 0, x.sibling = null, x;
    }
    function i(x, b, O) {
      return x.index = O, t ? (O = x.alternate, O !== null ? (O = O.index, O < b ? (x.flags |= 2, b) : O) : (x.flags |= 134217730, b)) : (x.flags |= 1048576, b);
    }
    function c(x) {
      return t && x.alternate === null && (x.flags |= 134217730), x;
    }
    function r(x, b, O, H) {
      return b === null || b.tag !== 6 ? (b = dc(O, x.mode, H), b.return = x, b) : (b = n(b, O), b.return = x, b);
    }
    function v(x, b, O, H) {
      var W = O.type;
      return W === Ct ? (x = C(
        x,
        b,
        O.props.children,
        H,
        O.key
      ), la(x, O), x) : b !== null && (b.elementType === W || typeof W == "object" && W !== null && W.$$typeof === mt && Ba(W) === b.type) ? (b = n(b, O.props), la(b, O), b.return = x, b) : (b = _u(
        O.type,
        O.key,
        O.props,
        null,
        x.mode,
        H
      ), la(b, O), b.return = x, b);
    }
    function z(x, b, O, H) {
      return b === null || b.tag !== 4 || b.stateNode.containerInfo !== O.containerInfo || b.stateNode.implementation !== O.implementation ? (b = hc(O, x.mode, H), b.return = x, b) : (b = n(b, O.children || []), b.return = x, b);
    }
    function C(x, b, O, H, W) {
      return b === null || b.tag !== 7 ? (b = Ca(
        O,
        x.mode,
        H,
        W
      ), b.return = x, b) : (b = n(b, O), b.return = x, b);
    }
    function w(x, b, O) {
      if (typeof b == "string" && b !== "" || typeof b == "number" || typeof b == "bigint")
        return b = dc(
          "" + b,
          x.mode,
          O
        ), b.return = x, b;
      if (typeof b == "object" && b !== null) {
        switch (b.$$typeof) {
          case Mt:
            return O = _u(
              b.type,
              b.key,
              b.props,
              null,
              x.mode,
              O
            ), la(O, b), O.return = x, O;
          case ft:
            return b = hc(
              b,
              x.mode,
              O
            ), b.return = x, b;
          case mt:
            return b = Ba(b), w(x, b, O);
        }
        if (Nt(b) || ut(b))
          return b = Ca(
            b,
            x.mode,
            O,
            null
          ), b.return = x, b;
        if (typeof b.then == "function")
          return w(x, Cu(b), O);
        if (b.$$typeof === $)
          return w(
            x,
            Nu(x, b),
            O
          );
        Du(x, b);
      }
      return null;
    }
    function E(x, b, O, H) {
      var W = b !== null ? b.key : null;
      if (typeof O == "string" && O !== "" || typeof O == "number" || typeof O == "bigint")
        return W !== null ? null : r(x, b, "" + O, H);
      if (typeof O == "object" && O !== null) {
        switch (O.$$typeof) {
          case Mt:
            return O.key === W ? v(x, b, O, H) : null;
          case ft:
            return O.key === W ? z(x, b, O, H) : null;
          case mt:
            return O = Ba(O), E(x, b, O, H);
        }
        if (Nt(O) || ut(O))
          return W !== null ? null : C(x, b, O, H, null);
        if (typeof O.then == "function")
          return E(
            x,
            b,
            Cu(O),
            H
          );
        if (O.$$typeof === $)
          return E(
            x,
            b,
            Nu(x, O),
            H
          );
        Du(x, O);
      }
      return null;
    }
    function M(x, b, O, H, W) {
      if (typeof H == "string" && H !== "" || typeof H == "number" || typeof H == "bigint")
        return x = x.get(O) || null, r(b, x, "" + H, W);
      if (typeof H == "object" && H !== null) {
        switch (H.$$typeof) {
          case Mt:
            return x = x.get(
              H.key === null ? O : H.key
            ) || null, v(b, x, H, W);
          case ft:
            return x = x.get(
              H.key === null ? O : H.key
            ) || null, z(b, x, H, W);
          case mt:
            return H = Ba(H), M(
              x,
              b,
              O,
              H,
              W
            );
        }
        if (Nt(H) || ut(H))
          return x = x.get(O) || null, C(b, x, H, W, null);
        if (typeof H.then == "function")
          return M(
            x,
            b,
            O,
            Cu(H),
            W
          );
        if (H.$$typeof === $)
          return M(
            x,
            b,
            O,
            Nu(b, H),
            W
          );
        Du(b, H);
      }
      return null;
    }
    function k(x, b, O, H) {
      for (var W = null, zt = null, st = b, ot = b = 0, Ft = null; st !== null && ot < O.length; ot++) {
        st.index > ot ? (Ft = st, st = null) : Ft = st.sibling;
        var jt = E(
          x,
          st,
          O[ot],
          H
        );
        if (jt === null) {
          st === null && (st = Ft);
          break;
        }
        t && st && jt.alternate === null && e(x, st), b = i(jt, b, ot), zt === null ? W = jt : zt.sibling = jt, zt = jt, st = Ft;
      }
      if (ot === O.length)
        return l(x, st), St && Hl(x, ot), W;
      if (st === null) {
        for (; ot < O.length; ot++)
          st = w(x, O[ot], H), st !== null && (b = i(
            st,
            b,
            ot
          ), zt === null ? W = st : zt.sibling = st, zt = st);
        return St && Hl(x, ot), W;
      }
      for (st = a(st); ot < O.length; ot++)
        Ft = M(
          st,
          x,
          ot,
          O[ot],
          H
        ), Ft !== null && (t && (jt = Ft.alternate, jt !== null && st.delete(jt.key === null ? ot : jt.key)), b = i(
          Ft,
          b,
          ot
        ), zt === null ? W = Ft : zt.sibling = Ft, zt = Ft);
      return t && st.forEach(function(_a) {
        return e(x, _a);
      }), St && Hl(x, ot), W;
    }
    function tt(x, b, O, H) {
      if (O == null) throw Error(u(151));
      for (var W = null, zt = null, st = b, ot = b = 0, Ft = null, jt = O.next(); st !== null && !jt.done; ot++, jt = O.next()) {
        st.index > ot ? (Ft = st, st = null) : Ft = st.sibling;
        var _a = E(x, st, jt.value, H);
        if (_a === null) {
          st === null && (st = Ft);
          break;
        }
        t && st && _a.alternate === null && e(x, st), b = i(_a, b, ot), zt === null ? W = _a : zt.sibling = _a, zt = _a, st = Ft;
      }
      if (jt.done)
        return l(x, st), St && Hl(x, ot), W;
      if (st === null) {
        for (; !jt.done; ot++, jt = O.next())
          jt = w(x, jt.value, H), jt !== null && (b = i(jt, b, ot), zt === null ? W = jt : zt.sibling = jt, zt = jt);
        return St && Hl(x, ot), W;
      }
      for (st = a(st); !jt.done; ot++, jt = O.next())
        jt = M(st, x, ot, jt.value, H), jt !== null && (t && (Ft = jt.alternate, Ft !== null && st.delete(
          Ft.key === null ? ot : Ft.key
        )), b = i(jt, b, ot), zt === null ? W = jt : zt.sibling = jt, zt = jt);
      return t && st.forEach(function(qy) {
        return e(x, qy);
      }), St && Hl(x, ot), W;
    }
    function vt(x, b, O, H) {
      if (typeof O == "object" && O !== null && O.type === Ct && O.key === null && O.props.ref === void 0 && (O = O.props.children), typeof O == "object" && O !== null) {
        switch (O.$$typeof) {
          case Mt:
            t: {
              for (var W = O.key; b !== null; ) {
                if (b.key === W) {
                  if (W = O.type, W === Ct) {
                    if (b.tag === 7) {
                      l(
                        x,
                        b.sibling
                      ), H = n(
                        b,
                        O.props.children
                      ), la(H, O), H.return = x, x = H;
                      break t;
                    }
                  } else if (b.elementType === W || typeof W == "object" && W !== null && W.$$typeof === mt && Ba(W) === b.type) {
                    l(
                      x,
                      b.sibling
                    ), H = n(b, O.props), la(H, O), H.return = x, x = H;
                    break t;
                  }
                  l(x, b);
                  break;
                } else e(x, b);
                b = b.sibling;
              }
              O.type === Ct ? (H = Ca(
                O.props.children,
                x.mode,
                H,
                O.key
              ), la(H, O), H.return = x, x = H) : (H = _u(
                O.type,
                O.key,
                O.props,
                null,
                x.mode,
                H
              ), la(H, O), H.return = x, x = H);
            }
            return c(x);
          case ft:
            t: {
              for (W = O.key; b !== null; ) {
                if (b.key === W)
                  if (b.tag === 4 && b.stateNode.containerInfo === O.containerInfo && b.stateNode.implementation === O.implementation) {
                    l(
                      x,
                      b.sibling
                    ), H = n(b, O.children || []), H.return = x, x = H;
                    break t;
                  } else {
                    l(x, b);
                    break;
                  }
                else e(x, b);
                b = b.sibling;
              }
              H = hc(O, x.mode, H), H.return = x, x = H;
            }
            return c(x);
          case mt:
            return O = Ba(O), vt(
              x,
              b,
              O,
              H
            );
        }
        if (Nt(O))
          return k(
            x,
            b,
            O,
            H
          );
        if (ut(O)) {
          if (W = ut(O), typeof W != "function") throw Error(u(150));
          return O = W.call(O), tt(
            x,
            b,
            O,
            H
          );
        }
        if (typeof O.then == "function")
          return vt(
            x,
            b,
            Cu(O),
            H
          );
        if (O.$$typeof === $)
          return vt(
            x,
            b,
            Nu(x, O),
            H
          );
        Du(x, O);
      }
      return typeof O == "string" && O !== "" || typeof O == "number" || typeof O == "bigint" ? (O = "" + O, b !== null && b.tag === 6 ? (l(x, b.sibling), H = n(b, O), H.return = x, x = H) : (l(x, b), H = dc(O, x.mode, H), H.return = x, x = H), c(x)) : l(x, b);
    }
    return function(x, b, O, H) {
      try {
        yi = 0;
        var W = vt(
          x,
          b,
          O,
          H
        );
        return pn = null, W;
      } catch (st) {
        if (st === yn || st === Mu) throw st;
        var zt = ze(29, st, null, x.mode);
        return zt.lanes = H, zt.return = x, zt;
      } finally {
      }
    };
  }
  var Ga = $f(!0), Pf = $f(!1), aa = !1;
  function xc(t) {
    t.updateQueue = {
      baseState: t.memoizedState,
      firstBaseUpdate: null,
      lastBaseUpdate: null,
      shared: { pending: null, lanes: 0, hiddenCallbacks: null },
      callbacks: null
    };
  }
  function zc(t, e) {
    t = t.updateQueue, e.updateQueue === t && (e.updateQueue = {
      baseState: t.baseState,
      firstBaseUpdate: t.firstBaseUpdate,
      lastBaseUpdate: t.lastBaseUpdate,
      shared: t.shared,
      callbacks: null
    });
  }
  function na(t) {
    return { lane: t, tag: 0, payload: null, callback: null, next: null };
  }
  function ia(t, e, l) {
    var a = t.updateQueue;
    if (a === null) return null;
    if (a = a.shared, (Dt & 2) !== 0) {
      var n = a.pending;
      return n === null ? e.next = e : (e.next = n.next, n.next = e), a.pending = e, e = bu(t), wf(t, null, l), e;
    }
    return Su(t, a, e, l), bu(t);
  }
  function pi(t, e, l) {
    if (e = e.updateQueue, e !== null && (e = e.shared, (l & 4194048) !== 0)) {
      var a = e.lanes;
      a &= t.pendingLanes, l |= a, e.lanes = l, Lr(t, l);
    }
  }
  function Tc(t, e) {
    var l = t.updateQueue, a = t.alternate;
    if (a !== null && (a = a.updateQueue, l === a)) {
      var n = null, i = null;
      if (l = l.firstBaseUpdate, l !== null) {
        do {
          var c = {
            lane: l.lane,
            tag: l.tag,
            payload: l.payload,
            callback: null,
            next: null
          };
          i === null ? n = i = c : i = i.next = c, l = l.next;
        } while (l !== null);
        i === null ? n = i = e : i = i.next = e;
      } else n = i = e;
      l = {
        baseState: a.baseState,
        firstBaseUpdate: n,
        lastBaseUpdate: i,
        shared: a.shared,
        callbacks: a.callbacks
      }, t.updateQueue = l;
      return;
    }
    t = l.lastBaseUpdate, t === null ? l.firstBaseUpdate = e : t.next = e, l.lastBaseUpdate = e;
  }
  var Oc = !1;
  function Si() {
    if (Oc) {
      var t = vn;
      if (t !== null) throw t;
    }
  }
  function bi(t, e, l, a) {
    Oc = !1;
    var n = t.updateQueue;
    aa = !1;
    var i = n.firstBaseUpdate, c = n.lastBaseUpdate, r = n.shared.pending;
    if (r !== null) {
      n.shared.pending = null;
      var v = r, z = v.next;
      v.next = null, c === null ? i = z : c.next = z, c = v;
      var C = t.alternate;
      C !== null && (C = C.updateQueue, r = C.lastBaseUpdate, r !== c && (r === null ? C.firstBaseUpdate = z : r.next = z, C.lastBaseUpdate = v));
    }
    if (i !== null) {
      var w = n.baseState;
      c = 0, C = z = v = null, r = i;
      do {
        var E = r.lane & -536870913, M = E !== r.lane;
        if (M ? (xt & E) === E : (a & E) === E) {
          E !== 0 && E === wa && (Oc = !0), C !== null && (C = C.next = {
            lane: 0,
            tag: r.tag,
            payload: r.payload,
            callback: null,
            next: null
          });
          t: {
            var k = t, tt = r;
            E = e;
            var vt = l;
            switch (tt.tag) {
              case 1:
                if (k = tt.payload, typeof k == "function") {
                  w = k.call(vt, w, E);
                  break t;
                }
                w = k;
                break t;
              case 3:
                k.flags = k.flags & -65537 | 128;
              case 0:
                if (k = tt.payload, E = typeof k == "function" ? k.call(vt, w, E) : k, E == null) break t;
                w = Z({}, w, E);
                break t;
              case 2:
                aa = !0;
            }
          }
          E = r.callback, E !== null && (t.flags |= 64, M && (t.flags |= 8192), M = n.callbacks, M === null ? n.callbacks = [E] : M.push(E));
        } else
          M = {
            lane: E,
            tag: r.tag,
            payload: r.payload,
            callback: r.callback,
            next: null
          }, C === null ? (z = C = M, v = w) : C = C.next = M, c |= E;
        if (r = r.next, r === null) {
          if (r = n.shared.pending, r === null)
            break;
          M = r, r = M.next, M.next = null, n.lastBaseUpdate = M, n.shared.pending = null;
        }
      } while (!0);
      C === null && (v = w), n.baseState = v, n.firstBaseUpdate = z, n.lastBaseUpdate = C, i === null && (n.shared.lanes = 0), da |= c, t.lanes = c, t.memoizedState = w;
    }
  }
  function td(t, e) {
    if (typeof t != "function")
      throw Error(u(191, t));
    t.call(e);
  }
  function ed(t, e) {
    var l = t.callbacks;
    if (l !== null)
      for (t.callbacks = null, t = 0; t < l.length; t++)
        td(l[t], e);
  }
  var ua = Ge(null), Ru = Ge(0);
  function ld(t, e) {
    t = Vl, pt(Ru, t), pt(ua, e), Vl = t | e.baseLanes;
  }
  function Nc() {
    pt(Ru, Vl), pt(ua, ua.current);
  }
  function jc() {
    Vl = Ru.current, $t(ua), $t(Ru);
  }
  var re = Ge(null), ge = null;
  function sa(t) {
    var e = t.alternate;
    pt(fe, fe.current & 1), pt(re, t), ge === null && (e === null || ua.current !== null || e.memoizedState !== null) && (ge = t);
  }
  function Mc(t) {
    pt(fe, fe.current), pt(re, t), ge === null && (ge = t);
  }
  function ad(t) {
    t.tag === 22 ? (pt(fe, fe.current), pt(re, t), ge === null && (ge = t)) : ca();
  }
  function ca() {
    pt(fe, fe.current), pt(re, re.current);
  }
  function Re(t) {
    $t(re), ge === t && (ge = null), $t(fe);
  }
  var fe = Ge(0);
  function _i(t, e) {
    pt(re, re.current), pt(fe, e);
  }
  function Ac(t) {
    $t(fe), $t(re), ge === t && (ge = null);
  }
  function Uu(t) {
    for (var e = t; e !== null; ) {
      if (e.tag === 13) {
        var l = e.memoizedState;
        if (l !== null && (l = l.dehydrated, l === null || Po(l) || tr(l)))
          return e;
      } else if (e.tag === 19 && e.memoizedProps.revealOrder !== "independent") {
        if ((e.flags & 128) !== 0) return e;
      } else if (e.child !== null) {
        e.child.return = e, e = e.child;
        continue;
      }
      if (e === t) break;
      for (; e.sibling === null; ) {
        if (e.return === null || e.return === t) return null;
        e = e.return;
      }
      e.sibling.return = e.return, e = e.sibling;
    }
    return null;
  }
  var Bl = 0, gt = null, qt = null, It = null, Hu = !1, Sn = !1, Ya = !1, wu = 0, Ei = 0, bn = null, nv = 0;
  function Xt() {
    throw Error(u(321));
  }
  function Cc(t, e) {
    if (e === null) return !1;
    for (var l = 0; l < e.length && l < t.length; l++)
      if (!De(t[l], e[l])) return !1;
    return !0;
  }
  function Dc(t, e, l, a, n, i) {
    return Bl = i, gt = e, e.memoizedState = null, e.updateQueue = null, e.lanes = 0, et.H = t === null || t.memoizedState === null ? Gd : Yd, Ya = !1, i = l(a, n), Ya = !1, Sn && (i = id(
      e,
      l,
      a,
      n
    )), nd(t), i;
  }
  function nd(t) {
    et.H = Qu;
    var e = qt !== null && qt.next !== null;
    if (Bl = 0, It = qt = gt = null, Hu = !1, Ei = 0, bn = null, e) throw Error(u(300));
    t === null || Wt || (t = t.dependencies, t !== null && Ou(t) && (Wt = !0));
  }
  function id(t, e, l, a) {
    gt = t;
    var n = 0;
    do {
      if (Sn && (bn = null), Ei = 0, Sn = !1, 25 <= n) throw Error(u(301));
      if (n += 1, It = qt = null, t.updateQueue != null) {
        var i = t.updateQueue;
        i.lastEffect = null, i.events = null, i.stores = null, i.memoCache != null && (i.memoCache.index = 0);
      }
      et.H = dv, i = e(l, a);
    } while (Sn);
    return i;
  }
  function iv() {
    var t = et.H, e = t.useState()[0];
    return e = typeof e.then == "function" ? xi(e) : e, t = t.useState()[0], (qt !== null ? qt.memoizedState : null) !== t && (gt.flags |= 1024), e;
  }
  function Rc() {
    var t = wu !== 0;
    return wu = 0, t;
  }
  function Uc(t, e, l) {
    e.updateQueue = t.updateQueue, e.flags &= -2053, t.lanes &= ~l;
  }
  function Hc(t) {
    if (Hu) {
      for (t = t.memoizedState; t !== null; ) {
        var e = t.queue;
        e !== null && (e.pending = null), t = t.next;
      }
      Hu = !1;
    }
    Bl = 0, It = qt = gt = null, Sn = !1, Ei = wu = 0, bn = null;
  }
  function pe() {
    var t = {
      memoizedState: null,
      baseState: null,
      baseQueue: null,
      queue: null,
      next: null
    };
    return It === null ? gt.memoizedState = It = t : It = It.next = t, It;
  }
  function Kt() {
    if (qt === null) {
      var t = gt.alternate;
      t = t !== null ? t.memoizedState : null;
    } else t = qt.next;
    var e = It === null ? gt.memoizedState : It.next;
    if (e !== null)
      It = e, qt = t;
    else {
      if (t === null)
        throw gt.alternate === null ? Error(u(467)) : Error(u(310));
      qt = t, t = {
        memoizedState: qt.memoizedState,
        baseState: qt.baseState,
        baseQueue: qt.baseQueue,
        queue: qt.queue,
        next: null
      }, It === null ? gt.memoizedState = It = t : It = It.next = t;
    }
    return It;
  }
  function qu() {
    return { lastEffect: null, events: null, stores: null, memoCache: null };
  }
  function xi(t) {
    var e = Ei;
    return Ei += 1, bn === null && (bn = []), t = If(bn, t, e), e = gt, (It === null ? e.memoizedState : It.next) === null && (e = e.alternate, et.H = e === null || e.memoizedState === null ? Gd : Yd), t;
  }
  function Bu(t) {
    if (t !== null && typeof t == "object") {
      if (typeof t.then == "function") return xi(t);
      if (t.$$typeof === G) return;
      if (t.$$typeof === $) return oe(t);
    }
    throw Error(u(438, String(t)));
  }
  function wc(t) {
    var e = null, l = gt.updateQueue;
    if (l !== null && (e = l.memoCache), e == null) {
      var a = gt.alternate;
      a !== null && (a = a.updateQueue, a !== null && (a = a.memoCache, a != null && (e = {
        data: a.data.map(function(n) {
          return n.slice();
        }),
        index: 0
      })));
    }
    if (e == null && (e = { data: [], index: 0 }), l === null && (l = qu(), gt.updateQueue = l), l.memoCache = e, l = e.data[e.index], l === void 0)
      for (l = e.data[e.index] = Array(t), a = 0; a < t; a++)
        l[a] = Ol;
    return e.index++, l;
  }
  function Ll(t, e) {
    return typeof e == "function" ? e(t) : e;
  }
  function Lu(t) {
    var e = Kt();
    return qc(e, qt, t);
  }
  function qc(t, e, l) {
    var a = t.queue;
    if (a === null) throw Error(u(311));
    a.lastRenderedReducer = l;
    var n = t.baseQueue, i = a.pending;
    if (i !== null) {
      if (n !== null) {
        var c = n.next;
        n.next = i.next, i.next = c;
      }
      e.baseQueue = n = i, a.pending = null;
    }
    if (i = t.baseState, n === null) t.memoizedState = i;
    else {
      e = n.next;
      var r = c = null, v = null, z = e, C = !1;
      do {
        var w = z.lane & -536870913;
        if (w !== z.lane ? (xt & w) === w : (Bl & w) === w) {
          var E = z.revertLane;
          if (E === 0)
            v !== null && (v = v.next = {
              lane: 0,
              revertLane: 0,
              gesture: null,
              action: z.action,
              hasEagerState: z.hasEagerState,
              eagerState: z.eagerState,
              next: null
            }), w === wa && (C = !0);
          else if ((Bl & E) === E) {
            z = z.next, E === wa && (C = !0);
            continue;
          } else
            w = {
              lane: 0,
              revertLane: z.revertLane,
              gesture: null,
              action: z.action,
              hasEagerState: z.hasEagerState,
              eagerState: z.eagerState,
              next: null
            }, v === null ? (r = v = w, c = i) : v = v.next = w, gt.lanes |= E, da |= E;
          w = z.action, Ya && l(i, w), i = z.hasEagerState ? z.eagerState : l(i, w);
        } else
          E = {
            lane: w,
            revertLane: z.revertLane,
            gesture: z.gesture,
            action: z.action,
            hasEagerState: z.hasEagerState,
            eagerState: z.eagerState,
            next: null
          }, v === null ? (r = v = E, c = i) : v = v.next = E, gt.lanes |= w, da |= w;
        z = z.next;
      } while (z !== null && z !== e);
      if (v === null ? c = i : v.next = r, !De(i, t.memoizedState) && (Wt = !0, C && (l = vn, l !== null)))
        throw l;
      t.memoizedState = i, t.baseState = c, t.baseQueue = v, a.lastRenderedState = i;
    }
    return n === null && (a.lanes = 0), [t.memoizedState, a.dispatch];
  }
  function Bc(t) {
    var e = Kt(), l = e.queue;
    if (l === null) throw Error(u(311));
    l.lastRenderedReducer = t;
    var a = l.dispatch, n = l.pending, i = e.memoizedState;
    if (n !== null) {
      l.pending = null;
      var c = n = n.next;
      do
        i = t(i, c.action), c = c.next;
      while (c !== n);
      De(i, e.memoizedState) || (Wt = !0), e.memoizedState = i, e.baseQueue === null && (e.baseState = i), l.lastRenderedState = i;
    }
    return [i, a];
  }
  function ud(t, e, l) {
    var a = gt, n = Kt(), i = St;
    if (i) {
      if (l === void 0) throw Error(u(407));
      l = l();
    } else l = e();
    var c = !De(
      (qt || n).memoizedState,
      l
    );
    if (c && (n.memoizedState = l, Wt = !0), n = n.queue, Yc(od.bind(null, a, n, t), [
      t
    ]), t = n.getSnapshot !== e || c || It !== null && (It.memoizedState.tag & 1) !== 0, _n(
      t ? 9 : 8,
      { destroy: void 0 },
      cd.bind(null, a, n, l, e),
      null
    ), t) {
      if (a.flags |= 2048, Bt === null) throw Error(u(349));
      i || (Bl & 127) !== 0 || sd(a, e, l);
    }
    return l;
  }
  function sd(t, e, l) {
    t.flags |= 16384, t = { getSnapshot: e, value: l }, e = gt.updateQueue, e === null ? (e = qu(), gt.updateQueue = e, e.stores = [t]) : (l = e.stores, l === null ? e.stores = [t] : l.push(t));
  }
  function cd(t, e, l, a) {
    e.value = l, e.getSnapshot = a, rd(e) && fd(t);
  }
  function od(t, e, l) {
    return l(function() {
      rd(e) && fd(t);
    });
  }
  function rd(t) {
    var e = t.getSnapshot;
    t = t.value;
    try {
      var l = e();
      return !De(t, l);
    } catch {
      return !0;
    }
  }
  function fd(t) {
    var e = Aa(t, 2);
    e !== null && je(e, t, 2);
  }
  function Lc(t) {
    var e = pe();
    if (typeof t == "function") {
      var l = t;
      if (t = l(), Ya) {
        Ve(!0);
        try {
          l();
        } finally {
          Ve(!1);
        }
      }
    }
    return e.memoizedState = e.baseState = t, e.queue = {
      pending: null,
      lanes: 0,
      dispatch: null,
      lastRenderedReducer: Ll,
      lastRenderedState: t
    }, e;
  }
  function dd(t, e, l, a) {
    return t.baseState = l, qc(
      t,
      qt,
      typeof a == "function" ? a : Ll
    );
  }
  function uv(t, e, l, a, n) {
    if (Vu(t)) throw Error(u(485));
    if (t = e.action, t !== null) {
      var i = {
        payload: n,
        action: t,
        next: null,
        isTransition: !0,
        status: "pending",
        value: null,
        reason: null,
        listeners: [],
        then: function(c) {
          i.listeners.push(c);
        }
      };
      et.T !== null ? l(!0) : i.isTransition = !1, a(i), l = e.pending, l === null ? (i.next = e.pending = i, hd(e, i)) : (i.next = l.next, e.pending = l.next = i);
    }
  }
  function hd(t, e) {
    var l = e.action, a = e.payload, n = t.state;
    if (e.isTransition) {
      var i = et.T, c = {};
      c.types = i !== null ? i.types : null, et.T = c;
      try {
        var r = l(n, a), v = et.S;
        v !== null && v(c, r), md(t, e, r);
      } catch (z) {
        Gc(t, e, z);
      } finally {
        i !== null && c.types !== null && (i.types = c.types), et.T = i;
      }
    } else
      try {
        i = l(n, a), md(t, e, i);
      } catch (z) {
        Gc(t, e, z);
      }
  }
  function md(t, e, l) {
    l !== null && typeof l == "object" && typeof l.then == "function" ? l.then(
      function(a) {
        gd(t, e, a);
      },
      function(a) {
        return Gc(t, e, a);
      }
    ) : gd(t, e, l);
  }
  function gd(t, e, l) {
    e.status = "fulfilled", e.value = l, vd(e), t.state = l, e = t.pending, e !== null && (l = e.next, l === e ? t.pending = null : (l = l.next, e.next = l, hd(t, l)));
  }
  function Gc(t, e, l) {
    var a = t.pending;
    if (t.pending = null, a !== null) {
      a = a.next;
      do
        e.status = "rejected", e.reason = l, vd(e), e = e.next;
      while (e !== a);
    }
    t.action = null;
  }
  function vd(t) {
    t = t.listeners;
    for (var e = 0; e < t.length; e++) (0, t[e])();
  }
  function yd(t, e) {
    return e;
  }
  function pd(t, e) {
    if (St) {
      var l = Bt.formState;
      if (l !== null) {
        t: {
          var a = gt;
          if (St) {
            if (Lt) {
              e: {
                for (var n = Lt, i = ke; n.nodeType !== 8; ) {
                  if (!i) {
                    n = null;
                    break e;
                  }
                  if (n = We(
                    n.nextSibling
                  ), n === null) {
                    n = null;
                    break e;
                  }
                }
                i = n.data, n = i === "F!" || i === "F" ? n : null;
              }
              if (n) {
                Lt = We(
                  n.nextSibling
                ), a = n.data === "F!";
                break t;
              }
            }
            ta(a);
          }
          a = !1;
        }
        a && (e = l[0]);
      }
    }
    return l = pe(), l.memoizedState = l.baseState = e, a = {
      pending: null,
      lanes: 0,
      dispatch: null,
      lastRenderedReducer: yd,
      lastRenderedState: e
    }, l.queue = a, l = qd.bind(
      null,
      gt,
      a
    ), a.dispatch = l, a = Lc(!1), i = Kc.bind(
      null,
      gt,
      !1,
      a.queue
    ), a = pe(), n = {
      state: e,
      dispatch: null,
      action: t,
      pending: null
    }, a.queue = n, l = uv.bind(
      null,
      gt,
      n,
      i,
      l
    ), n.dispatch = l, a.memoizedState = t, [e, l, !1];
  }
  function Sd(t) {
    var e = Kt();
    return bd(e, qt, t);
  }
  function bd(t, e, l) {
    if (e = qc(
      t,
      e,
      yd
    )[0], t = Lu(Ll)[0], typeof e == "object" && e !== null && typeof e.then == "function")
      try {
        var a = xi(e);
      } catch (c) {
        throw c === yn ? Mu : c;
      }
    else a = e;
    e = Kt();
    var n = e.queue, i = n.dispatch;
    return l !== e.memoizedState && (gt.flags |= 2048, _n(
      9,
      { destroy: void 0 },
      sv.bind(null, n, l),
      null
    )), [a, i, t];
  }
  function sv(t, e) {
    t.action = e;
  }
  function _d(t) {
    var e = Kt(), l = qt;
    if (l !== null)
      return bd(e, l, t);
    Kt(), e = e.memoizedState, l = Kt();
    var a = l.queue.dispatch;
    return l.memoizedState = t, [e, a, !1];
  }
  function _n(t, e, l, a) {
    return t = { tag: t, create: l, deps: a, inst: e, next: null }, e = gt.updateQueue, e === null && (e = qu(), gt.updateQueue = e), l = e.lastEffect, l === null ? e.lastEffect = t.next = t : (a = l.next, l.next = t, t.next = a, e.lastEffect = t), t;
  }
  function Ed() {
    return Kt().memoizedState;
  }
  function Gu(t, e, l, a) {
    var n = pe();
    gt.flags |= t, n.memoizedState = _n(
      1 | e,
      { destroy: void 0 },
      l,
      a === void 0 ? null : a
    );
  }
  function Yu(t, e, l, a) {
    var n = Kt();
    a = a === void 0 ? null : a;
    var i = n.memoizedState.inst;
    qt !== null && a !== null && Cc(a, qt.memoizedState.deps) ? n.memoizedState = _n(e, i, l, a) : (gt.flags |= t, n.memoizedState = _n(
      1 | e,
      i,
      l,
      a
    ));
  }
  function xd(t, e) {
    Gu(8390656, 8, t, e);
  }
  function Yc(t, e) {
    Yu(2048, 8, t, e);
  }
  function cv(t) {
    gt.flags |= 4;
    var e = gt.updateQueue;
    if (e === null)
      e = qu(), gt.updateQueue = e, e.events = [t];
    else {
      var l = e.events;
      l === null ? e.events = [t] : l.push(t);
    }
  }
  function zd(t) {
    var e = Kt().memoizedState;
    return cv({ ref: e, nextImpl: t }), function() {
      if ((Dt & 2) !== 0) throw Error(u(440));
      return e.impl.apply(void 0, arguments);
    };
  }
  function Td(t, e) {
    return Yu(4, 2, t, e);
  }
  function Od(t, e) {
    return Yu(4, 4, t, e);
  }
  function Nd(t, e) {
    if (typeof e == "function") {
      t = t();
      var l = e(t);
      return function() {
        typeof l == "function" ? l() : e(null);
      };
    }
    if (e != null)
      return t = t(), e.current = t, function() {
        e.current = null;
      };
  }
  function jd(t, e, l) {
    l = l != null ? l.concat([t]) : null, Yu(4, 4, Nd.bind(null, e, t), l);
  }
  function Vc() {
  }
  function Md(t, e) {
    var l = Kt();
    e = e === void 0 ? null : e;
    var a = l.memoizedState;
    return e !== null && Cc(e, a[1]) ? a[0] : (l.memoizedState = [t, e], t);
  }
  function Ad(t, e) {
    var l = Kt();
    e = e === void 0 ? null : e;
    var a = l.memoizedState;
    if (e !== null && Cc(e, a[1]))
      return a[0];
    if (a = t(), Ya) {
      Ve(!0);
      try {
        t();
      } finally {
        Ve(!1);
      }
    }
    return l.memoizedState = [a, e], a;
  }
  function Qc(t, e, l) {
    return l === void 0 || (Bl & 1073741824) !== 0 && (xt & 261930) === 0 ? t.memoizedState = e : (t.memoizedState = l, t = Gh(), gt.lanes |= t, da |= t, l);
  }
  function Cd(t, e, l, a) {
    return De(l, e) ? l : ua.current !== null ? (t = Qc(t, l, a), De(t, e) || (Wt = !0), t) : (Bl & 106) === 0 || (Bl & 1073741824) !== 0 && (xt & 261930) === 0 ? (Wt = !0, t.memoizedState = l) : (t = Gh(), gt.lanes |= t, da |= t, e);
  }
  function Dd(t, e, l, a, n) {
    var i = dt.p;
    dt.p = i !== 0 && 8 > i ? i : 8;
    var c = et.T, r = {};
    r.types = c !== null ? c.types : null, et.T = r, Kc(t, !1, e, l);
    try {
      var v = n(), z = et.S;
      if (z !== null && z(r, v), v !== null && typeof v == "object" && typeof v.then == "function") {
        var C = av(
          v,
          a
        );
        zi(
          t,
          e,
          C,
          qe(t)
        );
      } else
        zi(
          t,
          e,
          a,
          qe(t)
        );
    } catch (w) {
      zi(
        t,
        e,
        { then: function() {
        }, status: "rejected", reason: w },
        qe()
      );
    } finally {
      dt.p = i, c !== null && r.types !== null && (c.types = r.types), et.T = c;
    }
  }
  function ov() {
  }
  function Xc(t, e, l, a) {
    if (t.tag !== 5) throw Error(u(476));
    var n = Rd(t).queue;
    Dd(
      t,
      n,
      e,
      Pe,
      l === null ? ov : function() {
        return Ud(t), l(a);
      }
    );
  }
  function Rd(t) {
    var e = t.memoizedState;
    if (e !== null) return e;
    e = {
      memoizedState: Pe,
      baseState: Pe,
      baseQueue: null,
      queue: {
        pending: null,
        lanes: 0,
        dispatch: null,
        lastRenderedReducer: Ll,
        lastRenderedState: Pe
      },
      next: null
    };
    var l = {};
    return e.next = {
      memoizedState: l,
      baseState: l,
      baseQueue: null,
      queue: {
        pending: null,
        lanes: 0,
        dispatch: null,
        lastRenderedReducer: Ll,
        lastRenderedState: l
      },
      next: null
    }, t.memoizedState = e, t = t.alternate, t !== null && (t.memoizedState = e), e;
  }
  function Ud(t) {
    var e = Rd(t);
    e.next === null && (e = t.alternate.memoizedState), zi(
      t,
      e.next.queue,
      {},
      qe()
    );
  }
  function Zc() {
    return oe(Gn);
  }
  function Hd() {
    return Kt().memoizedState;
  }
  function wd() {
    return Kt().memoizedState;
  }
  function rv(t) {
    for (var e = t.return; e !== null; ) {
      switch (e.tag) {
        case 24:
        case 3:
          var l = qe();
          t = na(l);
          var a = ia(e, t, l);
          a !== null && (je(a, e, l), pi(a, e, l)), e = { cache: Sc() }, t.payload = e;
          return;
      }
      e = e.return;
    }
  }
  function fv(t, e, l) {
    var a = qe();
    l = {
      lane: a,
      revertLane: 0,
      gesture: null,
      action: l,
      hasEagerState: !1,
      eagerState: null,
      next: null
    }, Vu(t) ? Bd(e, l) : (l = rc(t, e, l, a), l !== null && (je(l, t, a), Ld(l, e, a)));
  }
  function qd(t, e, l) {
    var a = qe();
    zi(t, e, l, a);
  }
  function zi(t, e, l, a) {
    var n = {
      lane: a,
      revertLane: 0,
      gesture: null,
      action: l,
      hasEagerState: !1,
      eagerState: null,
      next: null
    };
    if (Vu(t)) Bd(e, n);
    else {
      var i = t.alternate;
      if (t.lanes === 0 && (i === null || i.lanes === 0) && (i = e.lastRenderedReducer, i !== null))
        try {
          var c = e.lastRenderedState, r = i(c, l);
          if (n.hasEagerState = !0, n.eagerState = r, De(r, c))
            return Su(t, e, n, 0), Bt === null && pu(), !1;
        } catch {
        } finally {
        }
      if (l = rc(t, e, n, a), l !== null)
        return je(l, t, a), Ld(l, e, a), !0;
    }
    return !1;
  }
  function Kc(t, e, l, a) {
    if (a = {
      lane: 2,
      revertLane: qo(),
      gesture: null,
      action: a,
      hasEagerState: !1,
      eagerState: null,
      next: null
    }, Vu(t)) {
      if (e) throw Error(u(479));
    } else
      e = rc(
        t,
        l,
        a,
        2
      ), e !== null && je(e, t, 2);
  }
  function Vu(t) {
    var e = t.alternate;
    return t === gt || e !== null && e === gt;
  }
  function Bd(t, e) {
    Sn = Hu = !0;
    var l = t.pending;
    l === null ? e.next = e : (e.next = l.next, l.next = e), t.pending = e;
  }
  function Ld(t, e, l) {
    if ((l & 4194048) !== 0) {
      var a = e.lanes;
      a &= t.pendingLanes, l |= a, e.lanes = l, Lr(t, l);
    }
  }
  var Qu = {
    readContext: oe,
    use: Bu,
    useCallback: Xt,
    useContext: Xt,
    useEffect: Xt,
    useImperativeHandle: Xt,
    useLayoutEffect: Xt,
    useInsertionEffect: Xt,
    useMemo: Xt,
    useReducer: Xt,
    useRef: Xt,
    useState: Xt,
    useDebugValue: Xt,
    useDeferredValue: Xt,
    useTransition: Xt,
    useSyncExternalStore: Xt,
    useId: Xt,
    useHostTransitionStatus: Xt,
    useFormState: Xt,
    useActionState: Xt,
    useOptimistic: Xt,
    useMemoCache: Xt,
    useCacheRefresh: Xt,
    useEffectEvent: Xt
  }, Gd = {
    readContext: oe,
    use: Bu,
    useCallback: function(t, e) {
      return pe().memoizedState = [
        t,
        e === void 0 ? null : e
      ], t;
    },
    useContext: oe,
    useEffect: xd,
    useImperativeHandle: function(t, e, l) {
      l = l != null ? l.concat([t]) : null, Gu(
        4194308,
        4,
        Nd.bind(null, e, t),
        l
      );
    },
    useLayoutEffect: function(t, e) {
      return Gu(4194308, 4, t, e);
    },
    useInsertionEffect: function(t, e) {
      Gu(4, 2, t, e);
    },
    useMemo: function(t, e) {
      var l = pe();
      e = e === void 0 ? null : e;
      var a = t();
      if (Ya) {
        Ve(!0);
        try {
          t();
        } finally {
          Ve(!1);
        }
      }
      return l.memoizedState = [a, e], a;
    },
    useReducer: function(t, e, l) {
      var a = pe();
      if (l !== void 0) {
        var n = l(e);
        if (Ya) {
          Ve(!0);
          try {
            l(e);
          } finally {
            Ve(!1);
          }
        }
      } else n = e;
      return a.memoizedState = a.baseState = n, t = {
        pending: null,
        lanes: 0,
        dispatch: null,
        lastRenderedReducer: t,
        lastRenderedState: n
      }, a.queue = t, t = t.dispatch = fv.bind(
        null,
        gt,
        t
      ), [a.memoizedState, t];
    },
    useRef: function(t) {
      var e = pe();
      return t = { current: t }, e.memoizedState = t;
    },
    useState: function(t) {
      t = Lc(t);
      var e = t.queue, l = qd.bind(null, gt, e);
      return e.dispatch = l, [t.memoizedState, l];
    },
    useDebugValue: Vc,
    useDeferredValue: function(t, e) {
      var l = pe();
      return Qc(l, t, e);
    },
    useTransition: function() {
      var t = Lc(!1);
      return t = Dd.bind(
        null,
        gt,
        t.queue,
        !0,
        !1
      ), pe().memoizedState = t, [!1, t];
    },
    useSyncExternalStore: function(t, e, l) {
      var a = gt, n = pe();
      if (St) {
        if (l === void 0)
          throw Error(u(407));
        l = l();
      } else {
        if (l = e(), Bt === null)
          throw Error(u(349));
        (xt & 127) !== 0 || sd(a, e, l);
      }
      n.memoizedState = l;
      var i = { value: l, getSnapshot: e };
      return n.queue = i, xd(od.bind(null, a, i, t), [
        t
      ]), a.flags |= 2048, _n(
        9,
        { destroy: void 0 },
        cd.bind(
          null,
          a,
          i,
          l,
          e
        ),
        null
      ), l;
    },
    useId: function() {
      var t = pe(), e = Bt.identifierPrefix;
      if (St) {
        var l = ml, a = hl;
        l = (a & ~(1 << 32 - Pt(a) - 1)).toString(32) + l, e = "_" + e + "R_" + l, l = wu++, 0 < l && (e += "H" + l.toString(32)), e += "_";
      } else
        l = nv++, e = "_" + e + "r_" + l.toString(32) + "_";
      return t.memoizedState = e;
    },
    useHostTransitionStatus: Zc,
    useFormState: pd,
    useActionState: pd,
    useOptimistic: function(t) {
      var e = pe();
      e.memoizedState = e.baseState = t;
      var l = {
        pending: null,
        lanes: 0,
        dispatch: null,
        lastRenderedReducer: null,
        lastRenderedState: null
      };
      return e.queue = l, e = Kc.bind(
        null,
        gt,
        !0,
        l
      ), l.dispatch = e, [t, e];
    },
    useMemoCache: wc,
    useCacheRefresh: function() {
      return pe().memoizedState = rv.bind(
        null,
        gt
      );
    },
    useEffectEvent: function(t) {
      var e = pe(), l = { impl: t };
      return e.memoizedState = l, function() {
        if ((Dt & 2) !== 0)
          throw Error(u(440));
        return l.impl.apply(void 0, arguments);
      };
    }
  }, Yd = {
    readContext: oe,
    use: Bu,
    useCallback: Md,
    useContext: oe,
    useEffect: Yc,
    useImperativeHandle: jd,
    useInsertionEffect: Td,
    useLayoutEffect: Od,
    useMemo: Ad,
    useReducer: Lu,
    useRef: Ed,
    useState: function() {
      return Lu(Ll);
    },
    useDebugValue: Vc,
    useDeferredValue: function(t, e) {
      var l = Kt();
      return Cd(
        l,
        qt.memoizedState,
        t,
        e
      );
    },
    useTransition: function() {
      var t = Lu(Ll)[0], e = Kt().memoizedState;
      return [
        typeof t == "boolean" ? t : xi(t),
        e
      ];
    },
    useSyncExternalStore: ud,
    useId: Hd,
    useHostTransitionStatus: Zc,
    useFormState: Sd,
    useActionState: Sd,
    useOptimistic: function(t, e) {
      var l = Kt();
      return dd(l, qt, t, e);
    },
    useMemoCache: wc,
    useCacheRefresh: wd,
    useEffectEvent: zd
  }, dv = {
    readContext: oe,
    use: Bu,
    useCallback: Md,
    useContext: oe,
    useEffect: Yc,
    useImperativeHandle: jd,
    useInsertionEffect: Td,
    useLayoutEffect: Od,
    useMemo: Ad,
    useReducer: Bc,
    useRef: Ed,
    useState: function() {
      return Bc(Ll);
    },
    useDebugValue: Vc,
    useDeferredValue: function(t, e) {
      var l = Kt();
      return qt === null ? Qc(l, t, e) : Cd(
        l,
        qt.memoizedState,
        t,
        e
      );
    },
    useTransition: function() {
      var t = Bc(Ll)[0], e = Kt().memoizedState;
      return [
        typeof t == "boolean" ? t : xi(t),
        e
      ];
    },
    useSyncExternalStore: ud,
    useId: Hd,
    useHostTransitionStatus: Zc,
    useFormState: _d,
    useActionState: _d,
    useOptimistic: function(t, e) {
      var l = Kt();
      return qt !== null ? dd(l, qt, t, e) : (l.baseState = t, [t, l.queue.dispatch]);
    },
    useMemoCache: wc,
    useCacheRefresh: wd,
    useEffectEvent: zd
  };
  function Jc(t, e, l, a) {
    e = t.memoizedState, l = l(a, e), l = l == null ? e : Z({}, e, l), t.memoizedState = l, t.lanes === 0 && (t.updateQueue.baseState = l);
  }
  var kc = {
    enqueueSetState: function(t, e, l) {
      t = t._reactInternals;
      var a = qe(), n = na(a);
      n.payload = e, l != null && (n.callback = l), e = ia(t, n, a), e !== null && (je(e, t, a), pi(e, t, a));
    },
    enqueueReplaceState: function(t, e, l) {
      t = t._reactInternals;
      var a = qe(), n = na(a);
      n.tag = 1, n.payload = e, l != null && (n.callback = l), e = ia(t, n, a), e !== null && (je(e, t, a), pi(e, t, a));
    },
    enqueueForceUpdate: function(t, e) {
      t = t._reactInternals;
      var l = qe(), a = na(l);
      a.tag = 2, e != null && (a.callback = e), e = ia(t, a, l), e !== null && (je(e, t, l), pi(e, t, l));
    }
  };
  function Vd(t, e, l, a, n, i, c) {
    return t = t.stateNode, typeof t.shouldComponentUpdate == "function" ? t.shouldComponentUpdate(a, i, c) : e.prototype && e.prototype.isPureReactComponent ? !ri(l, a) || !ri(n, i) : !0;
  }
  function Qd(t, e, l, a) {
    t = e.state, typeof e.componentWillReceiveProps == "function" && e.componentWillReceiveProps(l, a), typeof e.UNSAFE_componentWillReceiveProps == "function" && e.UNSAFE_componentWillReceiveProps(l, a), e.state !== t && kc.enqueueReplaceState(e, e.state, null);
  }
  function Va(t, e) {
    var l = e;
    if ("ref" in e) {
      l = {};
      for (var a in e)
        a !== "ref" && (l[a] = e[a]);
    }
    if (t = t.defaultProps) {
      l === e && (l = Z({}, l));
      for (var n in t)
        l[n] === void 0 && (l[n] = t[n]);
    }
    return l;
  }
  function Xd(t) {
    yu(t);
  }
  function Zd(t) {
    console.error(t);
  }
  function Kd(t) {
    yu(t);
  }
  function Xu(t, e) {
    try {
      var l = t.onUncaughtError;
      l(e.value, { componentStack: e.stack });
    } catch (a) {
      setTimeout(function() {
        throw a;
      });
    }
  }
  function Jd(t, e, l) {
    try {
      var a = t.onCaughtError;
      a(l.value, {
        componentStack: l.stack,
        errorBoundary: e.tag === 1 ? e.stateNode : null
      });
    } catch (n) {
      setTimeout(function() {
        throw n;
      });
    }
  }
  function Ic(t, e, l) {
    return l = na(l), l.tag = 3, l.payload = { element: null }, l.callback = function() {
      Xu(t, e);
    }, l;
  }
  function kd(t) {
    return t = na(t), t.tag = 3, t;
  }
  function Id(t, e, l, a) {
    var n = l.type.getDerivedStateFromError;
    if (typeof n == "function") {
      var i = a.value;
      t.payload = function() {
        return n(i);
      }, t.callback = function() {
        Jd(e, l, a);
      };
    }
    var c = l.stateNode;
    c !== null && typeof c.componentDidCatch == "function" && (t.callback = function() {
      Jd(e, l, a), typeof n != "function" && (ha === null ? ha = /* @__PURE__ */ new Set([this]) : ha.add(this));
      var r = a.stack;
      this.componentDidCatch(a.value, {
        componentStack: r !== null ? r : ""
      });
    });
  }
  function hv(t, e, l, a, n) {
    if (l.flags |= 32768, a !== null && typeof a == "object" && typeof a.then == "function") {
      if (e = l.alternate, e !== null && Ua(
        e,
        l,
        n,
        !0
      ), l = re.current, l !== null) {
        switch (l.tag) {
          case 31:
          case 13:
          case 19:
            return ge === null ? fs() : l.alternate === null && Zt === 0 && (Zt = 3), l.flags &= -257, l.flags |= 65536, l.lanes = n, a === Au ? l.flags |= 16384 : (e = l.updateQueue, e === null ? l.updateQueue = /* @__PURE__ */ new Set([a]) : e.add(a), Uo(t, a, n)), !1;
          case 22:
            return l.flags |= 65536, a === Au ? l.flags |= 16384 : (e = l.updateQueue, e === null ? (e = {
              transitions: null,
              markerInstances: null,
              retryQueue: /* @__PURE__ */ new Set([a])
            }, l.updateQueue = e) : (l = e.retryQueue, l === null ? e.retryQueue = /* @__PURE__ */ new Set([a]) : l.add(a)), Uo(t, a, n)), !1;
        }
        throw Error(u(435, l.tag));
      }
      return Uo(t, a, n), fs(), !1;
    }
    if (St)
      return e = re.current, e !== null ? ((e.flags & 65536) === 0 && (e.flags |= 256), e.flags |= 65536, e.lanes = n, a !== gc && (t = Error(u(422), { cause: a }), hi(Ze(t, l)))) : (a !== gc && (e = Error(u(423), {
        cause: a
      }), hi(
        Ze(e, l)
      )), t = t.current.alternate, t.flags |= 65536, n &= -n, t.lanes |= n, a = Ze(a, l), n = Ic(
        t.stateNode,
        a,
        n
      ), Tc(t, n), Zt !== 4 && (Zt = 2)), !1;
    var i = Error(u(520), { cause: a });
    if (i = Ze(i, l), Di === null ? Di = [i] : Di.push(i), Zt !== 4 && (Zt = 2), e === null) return !0;
    a = Ze(a, l), l = e;
    do {
      switch (l.tag) {
        case 3:
          return l.flags |= 65536, t = n & -n, l.lanes |= t, t = Ic(l.stateNode, a, t), Tc(l, t), !1;
        case 1:
          if (e = l.type, i = l.stateNode, (l.flags & 128) === 0 && (typeof e.getDerivedStateFromError == "function" || i !== null && typeof i.componentDidCatch == "function" && (ha === null || !ha.has(i))))
            return l.flags |= 65536, n &= -n, l.lanes |= n, n = kd(n), Id(
              n,
              t,
              l,
              a
            ), Tc(l, n), !1;
          break;
        case 22:
          if (l.memoizedState !== null)
            return l.flags |= 65536, !1;
      }
      l = l.return;
    } while (l !== null);
    return !1;
  }
  var Wc = Error(u(461)), Wt = !1;
  function te(t, e, l, a) {
    e.child = t === null ? Pf(e, null, l, a) : Ga(
      e,
      t.child,
      l,
      a
    );
  }
  function Wd(t, e, l, a, n) {
    l = l.render;
    var i = e.ref;
    if ("ref" in a) {
      var c = {};
      for (var r in a)
        r !== "ref" && (c[r] = a[r]);
    } else c = a;
    return Ha(e), a = Dc(
      t,
      e,
      l,
      c,
      i,
      n
    ), r = Rc(), t !== null && !Wt ? (Uc(t, e, n), Gl(t, e, n)) : (St && r && xu(e), e.flags |= 1, te(t, e, a, n), e.child);
  }
  function Fd(t, e, l, a, n) {
    if (t === null) {
      var i = l.type;
      return typeof i == "function" && !fc(i) && i.defaultProps === void 0 && l.compare === null ? (e.tag = 15, e.type = i, $d(
        t,
        e,
        i,
        a,
        n
      )) : (t = _u(
        l.type,
        null,
        a,
        e,
        e.mode,
        n
      ), t.ref = e.ref, t.return = e, e.child = t);
    }
    if (i = t.child, !no(t, n)) {
      var c = i.memoizedProps;
      if (l = l.compare, l = l !== null ? l : ri, l(c, a) && t.ref === e.ref)
        return Gl(t, e, n);
    }
    return e.flags |= 1, t = Ul(i, a), t.ref = e.ref, t.return = e, e.child = t;
  }
  function $d(t, e, l, a, n) {
    if (t !== null) {
      var i = t.memoizedProps;
      if (ri(i, a) && t.ref === e.ref)
        if (Wt = !1, e.pendingProps = a = i, no(t, n))
          (t.flags & 131072) !== 0 && (Wt = !0);
        else
          return e.lanes = t.lanes, Gl(t, e, n);
    }
    return Fc(
      t,
      e,
      l,
      a,
      n
    );
  }
  function Pd(t, e, l, a) {
    var n = a.children, i = t !== null ? t.memoizedState : null;
    if (t === null && e.stateNode === null && (e.stateNode = {
      _visibility: 1,
      _pendingMarkers: null,
      _retryCache: null,
      _transitions: null
    }), a.mode === "hidden") {
      if ((e.flags & 128) !== 0) {
        if (i = i !== null ? i.baseLanes | l : l, t !== null) {
          for (a = e.child = t.child, n = 0; a !== null; )
            n = n | a.lanes | a.childLanes, a = a.sibling;
          a = n & ~i;
        } else a = 0, e.child = null;
        return th(
          t,
          e,
          i,
          l,
          a
        );
      }
      if ((l & 536870912) !== 0)
        e.memoizedState = { baseLanes: 0, cachePool: null }, t !== null && ju(
          e,
          i !== null ? i.cachePool : null
        ), i !== null ? ld(e, i) : Nc(), ad(e);
      else
        return a = e.lanes = 536870912, th(
          t,
          e,
          i !== null ? i.baseLanes | l : l,
          l,
          a
        );
    } else
      i !== null ? (ju(e, i.cachePool), ld(e, i), ca(), e.memoizedState = null) : (t !== null && ju(e, null), Nc(), ca());
    return te(t, e, n, l), e.child;
  }
  function Ti(t, e) {
    return t !== null && t.tag === 22 || e.stateNode !== null || (e.stateNode = {
      _visibility: 1,
      _pendingMarkers: null,
      _retryCache: null,
      _transitions: null
    }), e.sibling;
  }
  function th(t, e, l, a, n) {
    var i = _c();
    return i = i === null ? null : { parent: kt._currentValue, pool: i }, e.memoizedState = {
      baseLanes: l,
      cachePool: i
    }, t !== null && ju(e, null), Nc(), ad(e), t !== null && Ua(t, e, a, !0), e.childLanes = n, null;
  }
  function Zu(t, e) {
    return e = Ku(
      { mode: e.mode, children: e.children },
      t.mode
    ), e.ref = t.ref, t.child = e, e.return = t, e;
  }
  function eh(t, e, l) {
    return Ga(e, t.child, null, l), t = Zu(e, e.pendingProps), t.flags |= 2, Re(e), e.memoizedState = null, t;
  }
  function mv(t, e, l) {
    var a = e.pendingProps, n = (e.flags & 128) !== 0;
    if (e.flags &= -129, t === null) {
      if (St) {
        if (a.mode === "hidden")
          return t = Zu(e, a), e.lanes = 536870912, t.memoizedState = { baseLanes: 0, cachePool: null }, Ti(null, t);
        if (Mc(e), (t = Lt) ? (t = Nm(
          t,
          ke
        ), t = t !== null && t.data === "&" ? t : null, t !== null && (e.memoizedState = {
          dehydrated: t,
          treeContext: $l !== null ? { id: hl, overflow: ml } : null,
          retryLane: 536870912,
          hydrationErrors: null
        }, l = Bf(t), l.return = e, e.child = l, ae = e, Lt = null)) : t = null, t === null) throw ta(e);
        return e.lanes = 536870912, null;
      }
      return Zu(e, a);
    }
    var i = t.memoizedState;
    if (i !== null) {
      var c = i.dehydrated;
      if (Mc(e), n)
        if (e.flags & 256)
          e.flags &= -257, e = eh(
            t,
            e,
            l
          );
        else if (e.memoizedState !== null)
          e.child = t.child, e.flags |= 128, e = null;
        else throw Error(u(558));
      else if (Wt || Ua(t, e, l, !1), n = (l & t.childLanes) !== 0, Wt || n) {
        if (ua.current === null) {
          if (a = Bt, a !== null && (c = Gr(a, l), c !== 0 && c !== i.retryLane))
            throw i.retryLane = c, Aa(t, c), je(a, t, c), Wc;
          fs();
        }
        e = eh(
          t,
          e,
          l
        );
      } else
        t = i.treeContext, Lt = We(c.nextSibling), ae = e, St = !0, Pl = null, ke = !1, t !== null && Yf(e, t), e = Zu(e, a), e.flags |= 134221824;
      return e;
    }
    return t = Ul(t.child, {
      mode: a.mode,
      children: a.children
    }), t.ref = e.ref, e.child = t, t.return = e, t;
  }
  function En(t, e) {
    var l = e.ref;
    if (l === null)
      t !== null && t.ref !== null && (e.flags |= 4194816);
    else {
      if (typeof l != "function" && typeof l != "object")
        throw Error(u(284));
      (t === null || t.ref !== l) && (e.flags |= 4194816);
    }
  }
  function Fc(t, e, l, a, n) {
    return Ha(e), l = Dc(
      t,
      e,
      l,
      a,
      void 0,
      n
    ), a = Rc(), t !== null && !Wt ? (Uc(t, e, n), Gl(t, e, n)) : (St && a && xu(e), e.flags |= 1, te(t, e, l, n), e.child);
  }
  function lh(t, e, l, a, n, i) {
    return Ha(e), e.updateQueue = null, l = id(
      e,
      a,
      l,
      n
    ), nd(t), a = Rc(), t !== null && !Wt ? (Uc(t, e, i), Gl(t, e, i)) : (St && a && xu(e), e.flags |= 1, te(t, e, l, i), e.child);
  }
  function ah(t, e, l, a, n) {
    if (Ha(e), e.stateNode === null) {
      var i = dn, c = l.contextType;
      typeof c == "object" && c !== null && (i = oe(c)), i = new l(a, i), e.memoizedState = i.state !== null && i.state !== void 0 ? i.state : null, i.updater = kc, e.stateNode = i, i._reactInternals = e, i = e.stateNode, i.props = a, i.state = e.memoizedState, i.refs = {}, xc(e), c = l.contextType, i.context = typeof c == "object" && c !== null ? oe(c) : dn, i.state = e.memoizedState, c = l.getDerivedStateFromProps, typeof c == "function" && (Jc(
        e,
        l,
        c,
        a
      ), i.state = e.memoizedState), typeof l.getDerivedStateFromProps == "function" || typeof i.getSnapshotBeforeUpdate == "function" || typeof i.UNSAFE_componentWillMount != "function" && typeof i.componentWillMount != "function" || (c = i.state, typeof i.componentWillMount == "function" && i.componentWillMount(), typeof i.UNSAFE_componentWillMount == "function" && i.UNSAFE_componentWillMount(), c !== i.state && kc.enqueueReplaceState(i, i.state, null), bi(e, a, i, n), Si(), i.state = e.memoizedState), typeof i.componentDidMount == "function" && (e.flags |= 4194308), a = !0;
    } else if (t === null) {
      i = e.stateNode;
      var r = e.memoizedProps, v = Va(l, r);
      i.props = v;
      var z = i.context, C = l.contextType;
      c = dn, typeof C == "object" && C !== null && (c = oe(C));
      var w = l.getDerivedStateFromProps;
      C = typeof w == "function" || typeof i.getSnapshotBeforeUpdate == "function", r = e.pendingProps !== r, C || typeof i.UNSAFE_componentWillReceiveProps != "function" && typeof i.componentWillReceiveProps != "function" || (r || z !== c) && Qd(
        e,
        i,
        a,
        c
      ), aa = !1;
      var E = e.memoizedState;
      i.state = E, bi(e, a, i, n), Si(), z = e.memoizedState, r || E !== z || aa ? (typeof w == "function" && (Jc(
        e,
        l,
        w,
        a
      ), z = e.memoizedState), (v = aa || Vd(
        e,
        l,
        v,
        a,
        E,
        z,
        c
      )) ? (C || typeof i.UNSAFE_componentWillMount != "function" && typeof i.componentWillMount != "function" || (typeof i.componentWillMount == "function" && i.componentWillMount(), typeof i.UNSAFE_componentWillMount == "function" && i.UNSAFE_componentWillMount()), typeof i.componentDidMount == "function" && (e.flags |= 4194308)) : (typeof i.componentDidMount == "function" && (e.flags |= 4194308), e.memoizedProps = a, e.memoizedState = z), i.props = a, i.state = z, i.context = c, a = v) : (typeof i.componentDidMount == "function" && (e.flags |= 4194308), a = !1);
    } else {
      i = e.stateNode, zc(t, e), c = e.memoizedProps, C = Va(l, c), i.props = C, w = e.pendingProps, E = i.context, z = l.contextType, v = dn, typeof z == "object" && z !== null && (v = oe(z)), r = l.getDerivedStateFromProps, (z = typeof r == "function" || typeof i.getSnapshotBeforeUpdate == "function") || typeof i.UNSAFE_componentWillReceiveProps != "function" && typeof i.componentWillReceiveProps != "function" || (c !== w || E !== v) && Qd(
        e,
        i,
        a,
        v
      ), aa = !1, E = e.memoizedState, i.state = E, bi(e, a, i, n), Si();
      var M = e.memoizedState;
      c !== w || E !== M || aa || t !== null && t.dependencies !== null && Ou(t.dependencies) ? (typeof r == "function" && (Jc(
        e,
        l,
        r,
        a
      ), M = e.memoizedState), (C = aa || Vd(
        e,
        l,
        C,
        a,
        E,
        M,
        v
      ) || t !== null && t.dependencies !== null && Ou(t.dependencies)) ? (z || typeof i.UNSAFE_componentWillUpdate != "function" && typeof i.componentWillUpdate != "function" || (typeof i.componentWillUpdate == "function" && i.componentWillUpdate(a, M, v), typeof i.UNSAFE_componentWillUpdate == "function" && i.UNSAFE_componentWillUpdate(
        a,
        M,
        v
      )), typeof i.componentDidUpdate == "function" && (e.flags |= 4), typeof i.getSnapshotBeforeUpdate == "function" && (e.flags |= 1024)) : (typeof i.componentDidUpdate != "function" || c === t.memoizedProps && E === t.memoizedState || (e.flags |= 4), typeof i.getSnapshotBeforeUpdate != "function" || c === t.memoizedProps && E === t.memoizedState || (e.flags |= 1024), e.memoizedProps = a, e.memoizedState = M), i.props = a, i.state = M, i.context = v, a = C) : (typeof i.componentDidUpdate != "function" || c === t.memoizedProps && E === t.memoizedState || (e.flags |= 4), typeof i.getSnapshotBeforeUpdate != "function" || c === t.memoizedProps && E === t.memoizedState || (e.flags |= 1024), a = !1);
    }
    return i = a, En(t, e), a = (e.flags & 128) !== 0, i || a ? (i = e.stateNode, l = a && typeof l.getDerivedStateFromError != "function" ? null : i.render(), e.flags |= 1, t !== null && a ? (e.child = Ga(
      e,
      t.child,
      null,
      n
    ), e.child = Ga(
      e,
      null,
      l,
      n
    )) : te(t, e, l, n), e.memoizedState = i.state, t = e.child) : t = Gl(
      t,
      e,
      n
    ), t;
  }
  function nh(t, e, l, a) {
    return Da(), e.flags |= 256, te(t, e, l, a), e.child;
  }
  var $c = {
    dehydrated: null,
    treeContext: null,
    retryLane: 0,
    hydrationErrors: null
  };
  function Pc(t) {
    return { baseLanes: t, cachePool: Jf() };
  }
  function to(t, e, l) {
    return t = t !== null ? t.childLanes & ~l : 0, e && (t |= we), t;
  }
  function ih(t, e, l) {
    var a = e.pendingProps, n = !1, i = (e.flags & 128) !== 0, c;
    if ((c = i) || (c = t !== null && t.memoizedState === null ? !1 : (fe.current & 2) !== 0), c && (n = !0, e.flags &= -129), c = (e.flags & 32) !== 0, e.flags &= -33, t === null) {
      if (St) {
        if (n ? sa(e) : ca(), (t = Lt) ? (t = Nm(
          t,
          ke
        ), t = t !== null && t.data !== "&" ? t : null, t !== null && (e.memoizedState = {
          dehydrated: t,
          treeContext: $l !== null ? { id: hl, overflow: ml } : null,
          retryLane: 536870912,
          hydrationErrors: null
        }, l = Bf(t), l.return = e, e.child = l, ae = e, Lt = null)) : t = null, t === null) throw ta(e);
        return tr(t) ? e.lanes = 32 : e.lanes = 536870912, null;
      }
      return i = a.children, a = a.fallback, n ? (ca(), n = e.mode, i = Ku(
        { mode: "hidden", children: i },
        n
      ), a = Ca(
        a,
        n,
        l,
        null
      ), i.return = e, a.return = e, i.sibling = a, e.child = i, a = e.child, a.memoizedState = Pc(l), a.childLanes = to(
        t,
        c,
        l
      ), e.memoizedState = $c, Ti(null, a)) : (sa(e), eo(e, i));
    }
    var r = t.memoizedState;
    if (r !== null) {
      var v = r.dehydrated;
      if (v !== null)
        return gv(
          t,
          e,
          i,
          c,
          a,
          v,
          r,
          l
        );
    }
    return n ? (ca(), n = a.fallback, i = e.mode, r = t.child, v = r.sibling, a = Ul(r, {
      mode: "hidden",
      children: a.children
    }), a.subtreeFlags = r.subtreeFlags & 1206910976, v !== null ? n = Ul(v, n) : (n = Ca(
      n,
      i,
      l,
      null
    ), n.flags |= 2), n.return = e, a.return = e, a.sibling = n, e.child = a, Ti(null, a), a = e.child, n = t.child.memoizedState, n === null ? n = Pc(l) : (i = n.cachePool, i !== null ? (r = kt._currentValue, i = i.parent !== r ? { parent: r, pool: r } : i) : i = Jf(), n = {
      baseLanes: n.baseLanes | l,
      cachePool: i
    }), a.memoizedState = n, a.childLanes = to(
      t,
      c,
      l
    ), e.memoizedState = $c, Ti(t.child, a)) : (sa(e), l = t.child, t = l.sibling, l = Ul(l, {
      mode: "visible",
      children: a.children
    }), l.return = e, l.sibling = null, t !== null && (c = e.deletions, c === null ? (e.deletions = [t], e.flags |= 16) : c.push(t)), e.child = l, e.memoizedState = null, l);
  }
  function eo(t, e) {
    return e = Ku(
      { mode: "visible", children: e },
      t.mode
    ), e.return = t, t.child = e;
  }
  function Ku(t, e) {
    return t = ze(22, t, null, e), t.lanes = 0, t;
  }
  function Ju(t, e, l) {
    return Ga(e, t.child, null, l), t = eo(
      e,
      e.pendingProps.children
    ), t.flags |= 2, e.memoizedState = null, t;
  }
  function gv(t, e, l, a, n, i, c, r) {
    if (l)
      return e.flags & 256 ? (sa(e), e.flags &= -257, Ju(
        t,
        e,
        r
      )) : e.memoizedState !== null ? (ca(), e.child = t.child, e.flags |= 128, null) : (ca(), i = n.fallback, c = e.mode, n = Ku(
        { mode: "visible", children: n.children },
        c
      ), i = Ca(
        i,
        c,
        r,
        null
      ), i.flags |= 2, n.return = e, i.return = e, n.sibling = i, e.child = n, Ga(e, t.child, null, r), n = e.child, n.memoizedState = Pc(r), n.childLanes = to(
        t,
        a,
        r
      ), e.memoizedState = $c, Ti(null, n));
    if (sa(e), tr(i)) {
      if (a = i.nextSibling && i.nextSibling.dataset, a) var v = a.dgst;
      return a = v, a !== "" && (n = Error(u(419)), n.stack = "", n.digest = a, hi({ value: n, source: null, stack: null })), Ju(
        t,
        e,
        r
      );
    }
    if (Wt || Ua(t, e, r, !1), a = (r & t.childLanes) !== 0, Wt || a) {
      if (ua.current !== null)
        return Ju(
          t,
          e,
          r
        );
      if (a = Bt, a !== null && (n = Gr(
        a,
        r
      ), n !== 0 && n !== c.retryLane))
        throw c.retryLane = n, Aa(t, n), je(a, t, n), Wc;
      return Po(i) || fs(), Ju(
        t,
        e,
        r
      );
    }
    return Po(i) ? (e.flags |= 192, e.child = t.child, null) : (t = c.treeContext, Lt = We(i.nextSibling), ae = e, St = !0, Pl = null, ke = !1, t !== null && Yf(e, t), e = eo(
      e,
      n.children
    ), e.flags |= 134221824, e);
  }
  function uh(t, e, l) {
    t.lanes |= e;
    var a = t.alternate;
    a !== null && (a.lanes |= e), Tu(t.return, e, l);
  }
  function sh(t) {
    for (var e = null; t !== null; ) {
      var l = t.alternate;
      l !== null && Uu(l) === null && (e = t), t = t.sibling;
    }
    return e;
  }
  function ku(t, e, l, a, n, i) {
    var c = t.memoizedState;
    c === null ? t.memoizedState = {
      isBackwards: e,
      rendering: null,
      renderingStartTime: 0,
      last: a,
      tail: l,
      tailMode: n,
      treeForkCount: i
    } : (c.isBackwards = e, c.rendering = null, c.renderingStartTime = 0, c.last = a, c.tail = l, c.tailMode = n, c.treeForkCount = i);
  }
  function lo(t) {
    var e = t.child;
    for (t.child = null; e !== null; ) {
      var l = e.sibling;
      e.sibling = t.child, t.child = e, e = l;
    }
  }
  function ao(t, e, l) {
    var a = e.pendingProps, n = a.revealOrder, i = a.tail;
    a = a.children;
    var c = fe.current;
    if (e.flags & 128)
      return _i(e, c), null;
    var r = (c & 2) !== 0;
    if (r ? (c = c & 1 | 2, e.flags |= 128) : c &= 1, _i(e, c), n === "backwards" && t !== null ? (lo(t), te(t, e, a, l), lo(t)) : te(t, e, a, l), a = St ? di : 0, !r && t !== null && (t.flags & 128) !== 0)
      t: for (t = e.child; t !== null; ) {
        if (t.tag === 13)
          t.memoizedState !== null && uh(t, l, e);
        else if (t.tag === 19)
          uh(t, l, e);
        else if (t.child !== null) {
          t.child.return = t, t = t.child;
          continue;
        }
        if (t === e) break t;
        for (; t.sibling === null; ) {
          if (t.return === null || t.return === e)
            break t;
          t = t.return;
        }
        t.sibling.return = t.return, t = t.sibling;
      }
    switch (n) {
      case "backwards":
        l = sh(e.child), l === null ? (n = e.child, e.child = null) : (n = l.sibling, l.sibling = null, lo(e)), ku(
          e,
          !0,
          n,
          null,
          i,
          a
        );
        break;
      case "unstable_legacy-backwards":
        for (l = null, n = e.child, e.child = null; n !== null; ) {
          if (t = n.alternate, t !== null && Uu(t) === null) {
            e.child = n;
            break;
          }
          t = n.sibling, n.sibling = l, l = n, n = t;
        }
        ku(
          e,
          !0,
          l,
          null,
          i,
          a
        );
        break;
      case "together":
        ku(
          e,
          !1,
          null,
          null,
          void 0,
          a
        );
        break;
      case "independent":
        e.memoizedState = null;
        break;
      default:
        l = sh(e.child), l === null ? (n = e.child, e.child = null) : (n = l.sibling, l.sibling = null), ku(
          e,
          !1,
          n,
          l,
          i,
          a
        );
    }
    return e.child;
  }
  function ch(t, e, l) {
    var a = e.pendingProps;
    return ea(e, e.type, a.value), te(t, e, a.children, l), e.child;
  }
  function Gl(t, e, l) {
    if (t !== null && (e.dependencies = t.dependencies), da |= e.lanes, (l & e.childLanes) === 0)
      if (t !== null) {
        if (Ua(
          t,
          e,
          l,
          !1
        ), (l & e.childLanes) === 0)
          return null;
      } else return null;
    if (t !== null && e.child !== t.child)
      throw Error(u(153));
    if (e.child !== null) {
      for (t = e.child, l = Ul(t, t.pendingProps), e.child = l, l.return = e; t.sibling !== null; )
        t = t.sibling, l = l.sibling = Ul(t, t.pendingProps), l.return = e;
      l.sibling = null;
    }
    return e.child;
  }
  function no(t, e) {
    return (t.lanes & e) !== 0 ? !0 : (t = t.dependencies, !!(t !== null && Ou(t)));
  }
  function vv(t, e, l) {
    switch (e.tag) {
      case 3:
        Kl(e, e.stateNode.containerInfo), ea(e, kt, t.memoizedState.cache), Da();
        break;
      case 27:
      case 5:
        ka(e);
        break;
      case 4:
        Kl(e, e.stateNode.containerInfo);
        break;
      case 10:
        ea(
          e,
          e.type,
          e.memoizedProps.value
        );
        break;
      case 31:
        if (e.memoizedState !== null)
          return e.flags |= 128, Mc(e), null;
        break;
      case 13:
        var a = e.memoizedState;
        if (a !== null) {
          if (a.dehydrated !== null)
            return sa(e), e.flags |= 128, null;
          a = Ua(
            t,
            e,
            l,
            !1
          );
          var n = e.child.childLanes;
          return a || (l & n) !== 0 ? ih(t, e, l) : (sa(e), t = Gl(
            t,
            e,
            l
          ), t !== null ? t.sibling : null);
        }
        sa(e);
        break;
      case 19:
        if (e.flags & 128)
          return ao(
            t,
            e,
            l
          );
        if (n = (t.flags & 128) !== 0, a = (l & e.childLanes) !== 0, a || (Ua(
          t,
          e,
          l,
          !1
        ), a = (l & e.childLanes) !== 0), n) {
          if (a)
            return ao(
              t,
              e,
              l
            );
          e.flags |= 128;
        }
        if (n = e.memoizedState, n !== null && (n.rendering = null, n.tail = null, n.lastEffect = null), _i(e, fe.current), a) break;
        return null;
      case 22:
        return e.lanes = 0, Pd(
          t,
          e,
          l,
          e.pendingProps
        );
      case 24:
        ea(e, kt, t.memoizedState.cache);
    }
    return Gl(t, e, l);
  }
  function oh(t, e, l) {
    if (t !== null)
      if (t.memoizedProps !== e.pendingProps)
        Wt = !0;
      else {
        if (!no(t, l) && (e.flags & 128) === 0)
          return Wt = !1, vv(
            t,
            e,
            l
          );
        Wt = (t.flags & 131072) !== 0;
      }
    else
      Wt = !1, St && (e.flags & 1048576) !== 0 && Gf(e, di, e.index);
    switch (e.lanes = 0, e.tag) {
      case 16:
        t: {
          var a = e.pendingProps;
          if (t = Ba(e.elementType), e.type = t, typeof t == "function")
            fc(t) ? (a = Va(t, a), e.tag = 1, e = ah(
              null,
              e,
              t,
              a,
              l
            )) : (e.tag = 0, e = Fc(
              null,
              e,
              t,
              a,
              l
            ));
          else {
            if (t != null) {
              var n = t.$$typeof;
              if (n === Y) {
                e.tag = 11, e = Wd(
                  null,
                  e,
                  t,
                  a,
                  l
                );
                break t;
              } else if (n === yt) {
                e.tag = 14, e = Fd(
                  null,
                  e,
                  t,
                  a,
                  l
                );
                break t;
              } else if (n === $) {
                e.tag = 10, e.type = t, e = ch(
                  null,
                  e,
                  l
                );
                break t;
              }
            }
            throw e = Ot(t) || t, Error(u(306, e, ""));
          }
        }
        return e;
      case 0:
        return Fc(
          t,
          e,
          e.type,
          e.pendingProps,
          l
        );
      case 1:
        return a = e.type, n = Va(
          a,
          e.pendingProps
        ), ah(
          t,
          e,
          a,
          n,
          l
        );
      case 3:
        t: {
          if (Kl(
            e,
            e.stateNode.containerInfo
          ), t === null) throw Error(u(387));
          a = e.pendingProps;
          var i = e.memoizedState;
          n = i.element, zc(t, e), bi(e, a, null, l);
          var c = e.memoizedState;
          if (a = c.cache, ea(e, kt, a), a !== i.cache && pc(
            e,
            [kt],
            l,
            !0
          ), Si(), a = c.element, i.isDehydrated)
            if (i = {
              element: a,
              isDehydrated: !1,
              cache: c.cache
            }, e.updateQueue.baseState = i, e.memoizedState = i, e.flags & 256) {
              e = nh(
                t,
                e,
                a,
                l
              );
              break t;
            } else if (a !== n) {
              n = Ze(
                Error(u(424)),
                e
              ), hi(n), e = nh(
                t,
                e,
                a,
                l
              );
              break t;
            } else {
              switch (t = e.stateNode.containerInfo, t.nodeType) {
                case 9:
                  t = t.body;
                  break;
                default:
                  t = t.nodeName === "HTML" ? t.ownerDocument.body : t;
              }
              for (Lt = We(t.firstChild), ae = e, St = !0, Pl = null, ke = !0, l = Pf(
                e,
                null,
                a,
                l
              ), e.child = l; l; )
                l.flags = l.flags & -3 | 134221824, l = l.sibling;
            }
          else {
            if (Da(), a === n) {
              e = Gl(
                t,
                e,
                l
              );
              break t;
            }
            te(t, e, a, l);
          }
          e = e.child;
        }
        return e;
      case 26:
        return En(t, e), t === null ? (l = Um(
          e.type,
          null,
          e.pendingProps,
          null
        )) ? e.memoizedState = l : St || (e.stateNode = hm(
          e.type,
          e.pendingProps,
          Ye.current,
          e
        )) : e.memoizedState = Um(
          e.type,
          t.memoizedProps,
          e.pendingProps,
          t.memoizedState
        ), null;
      case 27:
        return ka(e), t === null && St && (a = e.stateNode = Am(
          e.type,
          e.pendingProps,
          Ye.current
        ), ae = e, ke = !0, n = Lt, va(e.type) ? (er = n, Lt = We(a.firstChild)) : Lt = n), te(
          t,
          e,
          e.pendingProps.children,
          l
        ), En(t, e), t === null && (e.flags |= 4194304), e.child;
      case 5:
        return t === null && St && ((n = a = Lt) && (a = ry(
          a,
          e.type,
          e.pendingProps,
          ke
        ), a !== null ? (e.stateNode = a, ae = e, Lt = We(a.firstChild), ke = !1, n = !0) : n = !1), n || ta(e)), ka(e), n = e.type, i = e.pendingProps, c = t !== null ? t.memoizedProps : null, a = i.children, Ko(n, i) ? a = null : c !== null && Ko(n, c) && (e.flags |= 32), e.memoizedState !== null && (n = Dc(
          t,
          e,
          iv,
          null,
          null,
          l
        ), Gn._currentValue = n), En(t, e), te(t, e, a, l), e.child;
      case 6:
        return t === null && St && ((t = l = Lt) && (l = fy(
          l,
          e.pendingProps,
          ke
        ), l !== null ? (e.stateNode = l, ae = e, Lt = null, t = !0) : t = !1), t || ta(e)), null;
      case 13:
        return ih(t, e, l);
      case 4:
        return Kl(
          e,
          e.stateNode.containerInfo
        ), a = e.pendingProps, t === null ? e.child = Ga(
          e,
          null,
          a,
          l
        ) : te(t, e, a, l), e.child;
      case 11:
        return Wd(
          t,
          e,
          e.type,
          e.pendingProps,
          l
        );
      case 7:
        return a = e.pendingProps, En(t, e), te(t, e, a, l), e.child;
      case 8:
        return te(
          t,
          e,
          e.pendingProps.children,
          l
        ), e.child;
      case 12:
        return te(
          t,
          e,
          e.pendingProps.children,
          l
        ), e.child;
      case 10:
        return ch(t, e, l);
      case 9:
        return n = e.type._context, a = e.pendingProps.children, Ha(e), n = oe(n), a = a(n), e.flags |= 1, te(t, e, a, l), e.child;
      case 14:
        return Fd(
          t,
          e,
          e.type,
          e.pendingProps,
          l
        );
      case 15:
        return $d(
          t,
          e,
          e.type,
          e.pendingProps,
          l
        );
      case 19:
        return ao(t, e, l);
      case 31:
        return mv(t, e, l);
      case 22:
        return Pd(
          t,
          e,
          l,
          e.pendingProps
        );
      case 24:
        return Ha(e), a = oe(kt), t === null ? (n = _c(), n === null && (n = Bt, i = Sc(), n.pooledCache = i, i.refCount++, i !== null && (n.pooledCacheLanes |= l), n = i), e.memoizedState = { parent: a, cache: n }, xc(e), ea(e, kt, n)) : ((t.lanes & l) !== 0 && (zc(t, e), bi(e, null, null, l), Si()), n = t.memoizedState, i = e.memoizedState, n.parent !== a ? (n = { parent: a, cache: a }, e.memoizedState = n, e.lanes === 0 && (e.memoizedState = e.updateQueue.baseState = n), ea(e, kt, a)) : (a = i.cache, ea(e, kt, a), a !== n.cache && pc(
          e,
          [kt],
          l,
          !0
        ))), te(
          t,
          e,
          e.pendingProps.children,
          l
        ), e.child;
      case 30:
        return e.stateNode === null && (e.stateNode = {
          autoName: null,
          paired: null,
          clones: null,
          ref: null
        }), a = e.pendingProps, a.name != null && a.name !== "auto" ? e.flags |= t === null ? 18882560 : 18874368 : St && xu(e), t !== null && t.memoizedProps.name !== a.name ? e.flags |= 4194816 : En(t, e), te(t, e, a.children, l), e.child;
      case 29:
        throw e.pendingProps;
    }
    throw Error(u(156, e.tag));
  }
  function Yl(t) {
    t.flags |= 4;
  }
  function io(t, e, l, a, n) {
    var i;
    if ((i = (t.mode & 32) !== 0) && (i = l === null ? Bm(e, a) : Bm(e, a) && (a.src !== l.src || a.srcSet !== l.srcSet)), i) {
      if (t.flags |= 16777216, (n & 335544128) === n)
        if (t.stateNode.complete) t.flags |= 8192;
        else if (Xh()) t.flags |= 8192;
        else
          throw La = Au, Ec;
    } else t.flags &= -16777217;
  }
  function rh(t, e) {
    if (e.type !== "stylesheet" || (e.state.loading & 4) !== 0)
      t.flags &= -16777217;
    else if (t.flags |= 16777216, !Lm(e))
      if (Xh()) t.flags |= 8192;
      else
        throw La = Au, Ec;
  }
  function Iu(t, e) {
    e !== null && (t.flags |= 4), t.flags & 16384 && (e = t.tag !== 22 ? Ee() : 536870912, t.lanes |= e, Nn |= e);
  }
  function Oi(t, e) {
    if (!St)
      switch (t.tailMode) {
        case "visible":
          break;
        case "collapsed":
          for (var l = t.tail, a = null; l !== null; )
            l.alternate !== null && (a = l), l = l.sibling;
          a === null ? e || t.tail === null ? t.tail = null : t.tail.sibling = null : a.sibling = null;
          break;
        default:
          for (e = t.tail, l = null; e !== null; )
            e.alternate !== null && (l = e), e = e.sibling;
          l === null ? t.tail = null : l.sibling = null;
      }
  }
  function Gt(t) {
    var e = t.alternate !== null && t.alternate.child === t.child, l = 0, a = 0;
    if (e)
      for (var n = t.child; n !== null; )
        l |= n.lanes | n.childLanes, a |= n.subtreeFlags & 1206910976, a |= n.flags & 1206910976, n.return = t, n = n.sibling;
    else
      for (n = t.child; n !== null; )
        l |= n.lanes | n.childLanes, a |= n.subtreeFlags, a |= n.flags, n.return = t, n = n.sibling;
    return t.subtreeFlags |= a, t.childLanes = l, e;
  }
  function yv(t, e, l) {
    var a = e.pendingProps;
    switch (mc(e), e.tag) {
      case 16:
      case 15:
      case 0:
      case 11:
      case 7:
      case 8:
      case 12:
      case 9:
      case 14:
        return Gt(e), null;
      case 1:
        return Gt(e), null;
      case 3:
        return l = e.stateNode, a = null, t !== null && (a = t.memoizedState.cache), e.memoizedState.cache !== a && (e.flags |= 2048), ql(kt), Jl(), l.pendingContext && (l.context = l.pendingContext, l.pendingContext = null), (t === null || t.child === null) && (gn(e) ? Yl(e) : t === null || t.memoizedState.isDehydrated && (e.flags & 256) === 0 || (e.flags |= 1024, vc())), Gt(e), null;
      case 26:
        var n = e.type, i = e.memoizedState;
        return t === null ? (Yl(e), i !== null ? (Gt(e), rh(e, i)) : (Gt(e), io(
          e,
          n,
          null,
          a,
          l
        ))) : i ? i !== t.memoizedState ? (Yl(e), Gt(e), rh(e, i)) : (Gt(e), e.flags &= -16777217) : (t = t.memoizedProps, t !== a && Yl(e), Gt(e), io(
          e,
          n,
          t,
          a,
          l
        )), null;
      case 27:
        if (Ia(e), l = Ye.current, n = e.type, t !== null && e.stateNode != null)
          t.memoizedProps !== a && Yl(e);
        else {
          if (!a) {
            if (e.stateNode === null)
              throw Error(u(166));
            return Gt(e), e.subtreeFlags &= -33554433, null;
          }
          t = ee.current, gn(e) ? Vf(e) : (t = Am(n, a, l), e.stateNode = t, Yl(e));
        }
        return Gt(e), e.subtreeFlags &= -33554433, null;
      case 5:
        if (Ia(e), n = e.type, t !== null && e.stateNode != null)
          t.memoizedProps !== a && Yl(e);
        else {
          if (!a) {
            if (e.stateNode === null)
              throw Error(u(166));
            return Gt(e), e.subtreeFlags &= -33554433, null;
          }
          if (i = ee.current, gn(e))
            Vf(e);
          else {
            var c = qi(
              Ye.current
            );
            switch (i) {
              case 1:
                i = c.createElementNS(
                  "http://www.w3.org/2000/svg",
                  n
                );
                break;
              case 2:
                i = c.createElementNS(
                  "http://www.w3.org/1998/Math/MathML",
                  n
                );
                break;
              default:
                switch (n) {
                  case "svg":
                    i = c.createElementNS(
                      "http://www.w3.org/2000/svg",
                      n
                    );
                    break;
                  case "math":
                    i = c.createElementNS(
                      "http://www.w3.org/1998/Math/MathML",
                      n
                    );
                    break;
                  case "script":
                    i = c.createElement("div"), i.innerHTML = "<script><\/script>", i = i.removeChild(
                      i.firstChild
                    );
                    break;
                  case "select":
                    i = typeof a.is == "string" ? c.createElement("select", {
                      is: a.is
                    }) : c.createElement("select"), a.multiple ? i.multiple = !0 : a.size && (i.size = a.size);
                    break;
                  default:
                    i = typeof a.is == "string" ? c.createElement(n, { is: a.is }) : c.createElement(n);
                }
            }
            i[ce] = e, i[xe] = a;
            t: for (c = e.child; c !== null; ) {
              if (c.tag === 5 || c.tag === 6)
                i.appendChild(c.stateNode);
              else if (c.tag !== 4 && c.tag !== 27 && c.child !== null) {
                c.child.return = c, c = c.child;
                continue;
              }
              if (c === e) break t;
              for (; c.sibling === null; ) {
                if (c.return === null || c.return === e)
                  break t;
                c = c.return;
              }
              c.sibling.return = c.return, c = c.sibling;
            }
            e.stateNode = i;
            t: switch (he(i, n, a), n) {
              case "button":
              case "input":
              case "select":
              case "textarea":
                a = !!a.autoFocus;
                break t;
              case "img":
                a = !0;
                break t;
              default:
                a = !1;
            }
            a && Yl(e);
          }
        }
        return Gt(e), e.subtreeFlags &= -33554433, io(
          e,
          e.type,
          t === null ? null : t.memoizedProps,
          e.pendingProps,
          l
        ), null;
      case 6:
        if (t && e.stateNode != null)
          t.memoizedProps !== a && Yl(e);
        else {
          if (typeof a != "string" && e.stateNode === null)
            throw Error(u(166));
          if (t = Ye.current, gn(e)) {
            if (t = e.stateNode, l = e.memoizedProps, a = null, n = ae, n !== null)
              switch (n.tag) {
                case 27:
                case 5:
                  a = n.memoizedProps;
              }
            t[ce] = e, t = !!(t.nodeValue === l || a !== null && a.suppressHydrationWarning === !0 || om(t.nodeValue, l)), t || ta(e, !0);
          } else
            t = qi(t).createTextNode(
              a
            ), t[ce] = e, e.stateNode = t;
        }
        return Gt(e), null;
      case 31:
        if (l = e.memoizedState, t === null || t.memoizedState !== null) {
          if (a = gn(e), l !== null) {
            if (t === null) {
              if (!a) throw Error(u(318));
              if (t = e.memoizedState, t = t !== null ? t.dehydrated : null, !t) throw Error(u(557));
              t[ce] = e;
            } else
              Da(), (e.flags & 128) === 0 && (e.memoizedState = null), e.flags |= 4;
            Gt(e), t = !1;
          } else
            l = vc(), t !== null && t.memoizedState !== null && (t.memoizedState.hydrationErrors = l), t = !0;
          if (!t)
            return e.flags & 256 ? (Re(e), e) : (Re(e), null);
          if ((e.flags & 128) !== 0)
            throw Error(u(558));
        }
        return Gt(e), null;
      case 13:
        if (a = e.memoizedState, t === null || t.memoizedState !== null && t.memoizedState.dehydrated !== null) {
          if (n = gn(e), a !== null && a.dehydrated !== null) {
            if (t === null) {
              if (!n) throw Error(u(318));
              if (n = e.memoizedState, n = n !== null ? n.dehydrated : null, !n) throw Error(u(317));
              n[ce] = e;
            } else
              Da(), (e.flags & 128) === 0 && (e.memoizedState = null), e.flags |= 4;
            Gt(e), n = !1;
          } else
            n = vc(), t !== null && t.memoizedState !== null && (t.memoizedState.hydrationErrors = n), n = !0;
          if (!n)
            return e.flags & 256 ? (Re(e), e) : (Re(e), null);
        }
        return Re(e), (e.flags & 128) !== 0 ? (e.lanes = l, e) : (l = a !== null, t = t !== null && t.memoizedState !== null, l && (a = e.child, n = null, a.alternate !== null && a.alternate.memoizedState !== null && a.alternate.memoizedState.cachePool !== null && (n = a.alternate.memoizedState.cachePool.pool), i = null, a.memoizedState !== null && a.memoizedState.cachePool !== null && (i = a.memoizedState.cachePool.pool), i !== n && (a.flags |= 2048)), l !== t && l && (e.child.flags |= 8192), Iu(e, e.updateQueue), Gt(e), null);
      case 4:
        return Jl(), t === null && Yo(e.stateNode.containerInfo), e.flags |= 67108864, Gt(e), null;
      case 10:
        return ql(e.type), Gt(e), null;
      case 19:
        if (Ac(e), a = e.memoizedState, a === null) return Gt(e), null;
        if (n = (e.flags & 128) !== 0, i = a.rendering, i === null)
          if (n) Oi(a, !1);
          else {
            if (Zt !== 0 || t !== null && (t.flags & 128) !== 0)
              for (t = e.child; t !== null; ) {
                if (i = Uu(t), i !== null) {
                  for (e.flags |= 128, Oi(a, !1), t = i.updateQueue, e.updateQueue = t, Iu(e, t), e.subtreeFlags = 0, t = l, l = e.child; l !== null; )
                    qf(l, t), l = l.sibling;
                  return _i(
                    e,
                    fe.current & 1 | 2
                  ), St && Hl(e, a.treeForkCount), e.child;
                }
                t = t.sibling;
              }
            a.tail !== null && ve() > ss && (e.flags |= 128, n = !0, Oi(a, !1), e.lanes = 4194304);
          }
        else {
          if (!n)
            if (t = Uu(i), t !== null) {
              if (e.flags |= 128, n = !0, t = t.updateQueue, e.updateQueue = t, Iu(e, t), Oi(a, !0), a.tail === null && a.tailMode !== "collapsed" && a.tailMode !== "visible" && !i.alternate && !St)
                return Gt(e), null;
            } else
              2 * ve() - a.renderingStartTime > ss && l !== 536870912 && (e.flags |= 128, n = !0, Oi(a, !1), e.lanes = 4194304);
          a.isBackwards ? (i.sibling = e.child, e.child = i) : (t = a.last, t !== null ? t.sibling = i : e.child = i, a.last = i);
        }
        if (a.tail !== null) {
          t = a.tail;
          t: {
            for (l = t; l !== null; ) {
              if (l.alternate !== null) {
                l = !1;
                break t;
              }
              l = l.sibling;
            }
            l = !0;
          }
          return a.rendering = t, a.tail = t.sibling, a.renderingStartTime = ve(), t.sibling = null, i = fe.current, i = n ? i & 1 | 2 : i & 1, a.tailMode === "visible" || a.tailMode === "collapsed" || !l || St ? _i(e, i) : (l = i, pt(re, e), pt(fe, l), ge === null && (ge = e)), St && Hl(e, a.treeForkCount), t;
        }
        return Gt(e), null;
      case 22:
      case 23:
        return Re(e), jc(), a = e.memoizedState !== null, t !== null ? t.memoizedState !== null !== a && (e.flags |= 8192) : a && (e.flags |= 8192), a ? (l & 536870912) !== 0 && (e.flags & 128) === 0 && (Gt(e), e.subtreeFlags & 6 && (e.flags |= 8192)) : Gt(e), l = e.updateQueue, l !== null && Iu(e, l.retryQueue), l = null, t !== null && t.memoizedState !== null && t.memoizedState.cachePool !== null && (l = t.memoizedState.cachePool.pool), a = null, e.memoizedState !== null && e.memoizedState.cachePool !== null && (a = e.memoizedState.cachePool.pool), a !== l && (e.flags |= 2048), t !== null && $t(qa), null;
      case 24:
        return l = null, t !== null && (l = t.memoizedState.cache), e.memoizedState.cache !== l && (e.flags |= 2048), ql(kt), Gt(e), null;
      case 25:
        return null;
      case 30:
        return e.flags |= 33554432, Gt(e), null;
    }
    throw Error(u(156, e.tag));
  }
  function pv(t, e) {
    switch (mc(e), e.tag) {
      case 1:
        return t = e.flags, t & 65536 ? (e.flags = t & -65537 | 128, e) : null;
      case 3:
        return ql(kt), Jl(), t = e.flags, (t & 65536) !== 0 && (t & 128) === 0 ? (e.flags = t & -65537 | 128, e) : null;
      case 26:
      case 27:
      case 5:
        return Ia(e), null;
      case 31:
        if (e.memoizedState !== null) {
          if (Re(e), e.alternate === null)
            throw Error(u(340));
          Da();
        }
        return t = e.flags, t & 65536 ? (e.flags = t & -65537 | 128, e) : null;
      case 13:
        if (Re(e), t = e.memoizedState, t !== null && t.dehydrated !== null) {
          if (e.alternate === null)
            throw Error(u(340));
          Da();
        }
        return t = e.flags, t & 65536 ? (e.flags = t & -65537 | 128, e) : null;
      case 19:
        return Ac(e), t = e.flags, t & 65536 ? (e.flags = t & -65537 | 128, t = e.memoizedState, t !== null && (t.rendering = null, t.tail = null), e.flags |= 4, e) : null;
      case 4:
        return Jl(), null;
      case 10:
        return ql(e.type), null;
      case 22:
      case 23:
        return Re(e), jc(), t !== null && $t(qa), t = e.flags, t & 65536 ? (e.flags = t & -65537 | 128, e) : null;
      case 24:
        return ql(kt), null;
      case 25:
        return null;
      default:
        return null;
    }
  }
  function fh(t, e) {
    switch (mc(e), e.tag) {
      case 3:
        ql(kt), Jl();
        break;
      case 26:
      case 27:
      case 5:
        Ia(e);
        break;
      case 4:
        Jl();
        break;
      case 31:
        e.memoizedState !== null && Re(e);
        break;
      case 13:
        Re(e);
        break;
      case 19:
        Ac(e);
        break;
      case 10:
        ql(e.type);
        break;
      case 22:
      case 23:
        Re(e), jc(), t !== null && $t(qa);
        break;
      case 24:
        ql(kt);
    }
  }
  function Ni(t, e) {
    try {
      var l = e.updateQueue, a = l !== null ? l.lastEffect : null;
      if (a !== null) {
        var n = a.next;
        l = n;
        do {
          if ((l.tag & t) === t) {
            a = void 0;
            var i = l.create, c = l.inst;
            a = i(), c.destroy = a;
          }
          l = l.next;
        } while (l !== n);
      }
    } catch (r) {
      Ht(e, e.return, r);
    }
  }
  function oa(t, e, l) {
    try {
      var a = e.updateQueue, n = a !== null ? a.lastEffect : null;
      if (n !== null) {
        var i = n.next;
        a = i;
        do {
          if ((a.tag & t) === t) {
            var c = a.inst, r = c.destroy;
            if (r !== void 0) {
              c.destroy = void 0, n = e;
              var v = l, z = r;
              try {
                z();
              } catch (C) {
                Ht(
                  n,
                  v,
                  C
                );
              }
            }
          }
          a = a.next;
        } while (a !== i);
      }
    } catch (C) {
      Ht(e, e.return, C);
    }
  }
  function dh(t) {
    var e = t.updateQueue;
    if (e !== null) {
      var l = t.stateNode;
      try {
        ed(e, l);
      } catch (a) {
        Ht(t, t.return, a);
      }
    }
  }
  function hh(t, e, l) {
    l.props = Va(
      t.type,
      t.memoizedProps
    ), l.state = t.memoizedState;
    try {
      l.componentWillUnmount();
    } catch (a) {
      Ht(t, e, a);
    }
  }
  function gl(t, e) {
    try {
      var l = t.ref;
      if (l !== null) {
        switch (t.tag) {
          case 26:
          case 27:
          case 5:
            var a = t.stateNode;
            break;
          case 30:
            var n = t.stateNode, i = Dl(t.memoizedProps, n);
            (n.ref === null || n.ref.name !== i) && (n.ref = bm(i)), a = n.ref;
            break;
          case 7:
            if (t.stateNode === null) {
              var c = new Be(t);
              p(
                t.child,
                !1,
                cy,
                c,
                void 0,
                void 0
              ), t.stateNode = c;
            }
            a = t.stateNode;
            break;
          default:
            a = t.stateNode;
        }
        typeof l == "function" ? t.refCleanup = l(a) : l.current = a;
      }
    } catch (r) {
      Ht(t, e, r);
    }
  }
  function de(t, e) {
    var l = t.ref, a = t.refCleanup;
    if (l !== null)
      if (typeof a == "function")
        try {
          a();
        } catch (n) {
          Ht(t, e, n);
        } finally {
          t.refCleanup = null, t = t.alternate, t != null && (t.refCleanup = null);
        }
      else if (typeof l == "function")
        try {
          l(null);
        } catch (n) {
          Ht(t, e, n);
        }
      else l.current = null;
  }
  function Wu(t, e) {
    if ((t.tag === 5 || t.tag === 27 || t.tag === 6) && t.alternate === null && e !== null)
      for (var l = 0; l < e.length; l++)
        Om(
          t.stateNode,
          e[l]
        );
  }
  function mh(t) {
    for (var e = t.return; e !== null && (so(e) && Om(t.stateNode, e.stateNode), !uo(e)); )
      e = e.return;
  }
  function ji(t) {
    for (var e = t.return; e !== null && (so(e) && oy(t.stateNode, e.stateNode), !uo(e)); )
      e = e.return;
  }
  function uo(t) {
    return t.tag === 5 || t.tag === 3 || t.tag === 27;
  }
  function so(t) {
    return t && t.tag === 7 && t.stateNode !== null;
  }
  function co(t) {
    var e = t.type, l = t.memoizedProps, a = t.stateNode;
    try {
      t: switch (e) {
        case "button":
        case "input":
        case "select":
        case "textarea":
          l.autoFocus && a.focus();
          break t;
        case "img":
          l.src ? a.src = l.src : l.srcSet && (a.srcset = l.srcSet);
      }
    } catch (n) {
      Ht(t, t.return, n);
    }
  }
  function oo(t, e, l) {
    try {
      var a = t.stateNode;
      Xv(a, t.type, l, e), a[xe] = e;
    } catch (n) {
      Ht(t, t.return, n);
    }
  }
  function gh(t) {
    return t.tag === 5 || t.tag === 3 || t.tag === 26 || t.tag === 27 && va(t.type) || t.tag === 4;
  }
  function ro(t) {
    t: for (; ; ) {
      for (; t.sibling === null; ) {
        if (t.return === null || gh(t.return)) return null;
        t = t.return;
      }
      for (t.sibling.return = t.return, t = t.sibling; t.tag !== 5 && t.tag !== 6 && t.tag !== 18; ) {
        if (t.tag === 27 && va(t.type) || t.flags & 2 || t.child === null || t.tag === 4) continue t;
        t.child.return = t, t = t.child;
      }
      if (!(t.flags & 2)) return t.stateNode;
    }
  }
  function fo(t, e, l, a) {
    var n = t.tag;
    if (n === 5 || n === 6)
      n = t.stateNode, e ? (l.nodeType === 9 ? l.body : l.nodeName === "HTML" ? l.ownerDocument.body : l).insertBefore(n, e) : (e = l.nodeType === 9 ? l.body : l.nodeName === "HTML" ? l.ownerDocument.body : l, e.appendChild(n), l = l._reactRootContainer, l != null || e.onclick !== null || (e.onclick = dl)), Wu(t, a), At = !0;
    else if (n !== 4 && (n === 27 && (Wu(t, a), a = null, va(t.type) && (l = t.stateNode, e = null)), t = t.child, t !== null))
      for (fo(
        t,
        e,
        l,
        a
      ), t = t.sibling; t !== null; )
        fo(
          t,
          e,
          l,
          a
        ), t = t.sibling;
  }
  function Fu(t, e, l, a) {
    var n = t.tag;
    if (n === 5 || n === 6)
      n = t.stateNode, e ? l.insertBefore(n, e) : l.appendChild(n), Wu(t, a), At = !0;
    else if (n !== 4 && (n === 27 && (Wu(t, a), a = null, va(t.type) && (l = t.stateNode)), t = t.child, t !== null))
      for (Fu(
        t,
        e,
        l,
        a
      ), t = t.sibling; t !== null; )
        Fu(
          t,
          e,
          l,
          a
        ), t = t.sibling;
  }
  function vh(t) {
    var e = t.stateNode, l = t.memoizedProps;
    try {
      for (var a = t.type, n = e.attributes; n.length; )
        e.removeAttributeNode(n[0]);
      he(e, a, l), e[ce] = t, e[xe] = l;
    } catch (i) {
      Ht(t, t.return, i);
    }
  }
  var $u = !1, Ue = null;
  function yh(t) {
    (t.tag === 30 || (t.subtreeFlags & 33554432) !== 0) && ($u = !0);
  }
  var vl = null;
  function ph() {
    var t = vl;
    return vl = null, t;
  }
  var Te = 0;
  function xn(t, e, l, a, n) {
    return Te = 0, Sh(
      t.child,
      e,
      l,
      a,
      n
    );
  }
  function Sh(t, e, l, a, n) {
    for (var i = !1; t !== null; ) {
      if (t.tag === 5) {
        var c = t.stateNode;
        if (a !== null) {
          var r = Io(c);
          a.push(r), r.view && (i = !0);
        } else
          i || Io(c).view && (i = !0);
        $u = !0, pm(
          c,
          Te === 0 ? e : e + "_" + Te,
          l
        ), Te++;
      } else (t.tag !== 22 || t.memoizedState === null) && (t.tag === 30 && n || Sh(
        t.child,
        e,
        l,
        a,
        n
      ) && (i = !0));
      t = t.sibling;
    }
    return i;
  }
  function yl(t, e) {
    for (; t !== null; )
      t.tag === 5 ? Sm(t.stateNode, t.memoizedProps) : (t.tag !== 22 || t.memoizedState === null) && (t.tag === 30 && e || yl(
        t.child,
        e
      )), t = t.sibling;
  }
  function Pu(t) {
    if ((t.subtreeFlags & 18874368) !== 0)
      for (t = t.child; t !== null; ) {
        if ((t.tag !== 22 || t.memoizedState === null) && (Pu(t), t.tag === 30 && (t.flags & 18874368) !== 0 && t.stateNode.paired)) {
          var e = t.memoizedProps;
          if (e.name == null || e.name === "auto")
            throw Error(u(544));
          var l = e.name;
          e = Rl(e.default, e.share), e !== "none" && (xn(
            t,
            l,
            e,
            null,
            !1
          ) || yl(t.child, !1));
        }
        t = t.sibling;
      }
  }
  function ho(t, e) {
    if (t.tag === 30) {
      var l = t.stateNode, a = t.memoizedProps, n = Dl(a, l), i = Rl(
        a.default,
        l.paired ? a.share : a.enter
      );
      i !== "none" ? xn(t, n, i, null, !1) ? (Pu(t), l.paired || e || Cn(t, a.onEnter)) : yl(t.child, !1) : Pu(t);
    } else if ((t.subtreeFlags & 33554432) !== 0)
      for (t = t.child; t !== null; )
        ho(t, e), t = t.sibling;
    else Pu(t);
  }
  function mo(t) {
    if (Ue !== null && Ue.size !== 0) {
      var e = Ue;
      if ((t.subtreeFlags & 18874368) !== 0)
        for (t = t.child; t !== null; ) {
          if (t.tag !== 22 || t.memoizedState === null) {
            if (t.tag === 30 && (t.flags & 18874368) !== 0) {
              var l = t.memoizedProps, a = l.name;
              if (a != null && a !== "auto") {
                var n = e.get(a);
                if (n !== void 0) {
                  var i = Rl(
                    l.default,
                    l.share
                  );
                  if (i !== "none" && (xn(
                    t,
                    a,
                    i,
                    null,
                    !1
                  ) ? (i = t.stateNode, n.paired = i, i.paired = n, Cn(t, l.onShare)) : yl(t.child, !1)), e.delete(a), e.size === 0) break;
                }
              }
            }
            mo(t);
          }
          t = t.sibling;
        }
    }
  }
  function go(t) {
    if (t.tag === 30) {
      var e = t.memoizedProps, l = Dl(e, t.stateNode), a = Ue !== null ? Ue.get(l) : void 0, n = Rl(
        e.default,
        a !== void 0 ? e.share : e.exit
      );
      n !== "none" && (xn(t, l, n, null, !1) ? a !== void 0 ? (n = t.stateNode, a.paired = n, n.paired = a, Ue.delete(l), Cn(t, e.onShare)) : Cn(t, e.onExit) : yl(t.child, !1)), Ue !== null && mo(t);
    } else if ((t.subtreeFlags & 33554432) !== 0)
      for (t = t.child; t !== null; )
        go(t), t = t.sibling;
    else
      Ue !== null && mo(t);
  }
  function bh(t) {
    for (t = t.child; t !== null; ) {
      if (t.tag === 30) {
        var e = t.memoizedProps, l = Dl(e, t.stateNode);
        e = Rl(e.default, e.update), t.flags &= -5, e !== "none" && xn(
          t,
          l,
          e,
          t.memoizedState = [],
          !1
        );
      } else
        (t.subtreeFlags & 33554432) !== 0 && bh(t);
      t = t.sibling;
    }
  }
  function vo(t) {
    if ((t.subtreeFlags & 18874368) !== 0)
      for (t = t.child; t !== null; ) {
        if (t.tag !== 22 || t.memoizedState === null) {
          if (t.tag === 30 && (t.flags & 18874368) !== 0) {
            var e = t.stateNode;
            e.paired !== null && (e.paired = null, yl(t.child, !1));
          }
          vo(t);
        }
        t = t.sibling;
      }
  }
  function ts(t) {
    if (t.tag === 30)
      t.stateNode.paired = null, yl(t.child, !1), vo(t);
    else if ((t.subtreeFlags & 33554432) !== 0)
      for (t = t.child; t !== null; )
        ts(t), t = t.sibling;
    else vo(t);
  }
  function _h(t) {
    for (t = t.child; t !== null; )
      t.tag === 30 ? yl(t.child, !1) : (t.subtreeFlags & 33554432) !== 0 && _h(t), t = t.sibling;
  }
  function yo(t, e, l, a, n, i, c) {
    for (var r = !1; e !== null; ) {
      if (e.tag === 5) {
        var v = e.stateNode;
        if (i !== null && Te < i.length) {
          var z = i[Te], C = Io(v);
          (z.view || C.view) && (r = !0);
          var w;
          if (w = (t.flags & 4) === 0)
            if (C.clip) w = !0;
            else {
              w = z.rect;
              var E = C.rect;
              w = w.y !== E.y || w.x !== E.x || w.height !== E.height || w.width !== E.width;
            }
          w && (t.flags |= 4), C.abs ? C = !z.abs : (z = z.rect, C = C.rect, C = z.height !== C.height || z.width !== C.width), C && (t.flags |= 32);
        } else t.flags |= 32;
        (t.flags & 4) !== 0 && pm(
          v,
          Te === 0 ? l : l + "_" + Te,
          n
        ), r && (t.flags & 4) !== 0 || (vl === null && (vl = []), vl.push(
          v,
          Te === 0 ? a : a + "_" + Te,
          e.memoizedProps
        )), Te++;
      } else (e.tag !== 22 || e.memoizedState === null) && (e.tag === 30 && c ? t.flags |= e.flags & 32 : yo(
        t,
        e.child,
        l,
        a,
        n,
        i,
        c
      ) && (r = !0));
      e = e.sibling;
    }
    return r;
  }
  function Eh(t, e) {
    for (t = t.child; t !== null; ) {
      if (t.tag === 30) {
        var l = t.memoizedProps, a = t.stateNode, n = Dl(l, a), i = Rl(l.default, l.update), c;
        c = t.memoizedState, t.memoizedState = null, a = t;
        var r = t.child;
        Te = 0, n = yo(
          a,
          r,
          n,
          n,
          i,
          c,
          !1
        ), (t.flags & 4) !== 0 && n && Cn(t, l.onUpdate);
      } else
        (t.subtreeFlags & 33554432) !== 0 && Eh(t);
      t = t.sibling;
    }
  }
  var ne = !1, Rt = !1, pl = !1, po = !1, xh = typeof WeakSet == "function" ? WeakSet : Set, ie = null, Sl = !1, Mi = !1, es = !1, So = !1;
  function Sv(t, e, l) {
    if (t = t.containerInfo, Xo = Yn, t = Nf(t), nc(t)) {
      if ("selectionStart" in t)
        var a = {
          start: t.selectionStart,
          end: t.selectionEnd
        };
      else
        t: {
          a = (a = t.ownerDocument) && a.defaultView || window;
          var n = a.getSelection && a.getSelection();
          if (n && n.rangeCount !== 0) {
            a = n.anchorNode;
            var i = n.anchorOffset, c = n.focusNode;
            n = n.focusOffset;
            try {
              a.nodeType, c.nodeType;
            } catch {
              a = null;
              break t;
            }
            var r = 0, v = -1, z = -1, C = 0, w = 0, E = t, M = null;
            e: for (; ; ) {
              for (var k; E !== a || i !== 0 && E.nodeType !== 3 || (v = r + i), E !== c || n !== 0 && E.nodeType !== 3 || (z = r + n), E.nodeType === 3 && (r += E.nodeValue.length), (k = E.firstChild) !== null; )
                M = E, E = k;
              for (; ; ) {
                if (E === t) break e;
                if (M === a && ++C === i && (v = r), M === c && ++w === n && (z = r), (k = E.nextSibling) !== null) break;
                E = M, M = E.parentNode;
              }
              E = k;
            }
            a = v === -1 || z === -1 ? null : { start: v, end: z };
          } else a = null;
        }
      a = a || { start: 0, end: 0 };
    } else a = null;
    for (Zo = { focusedElem: t, selectionRange: a }, Yn = !1, l = (l & 335544064) === l, ie = e, e = l ? 9270 : 1024; ie !== null; ) {
      if (t = ie, l && (a = t.deletions, a !== null))
        for (i = 0; i < a.length; i++)
          l && go(a[i]);
      if (t.alternate === null && (t.flags & 2) !== 0)
        l && yh(t), ls(l);
      else {
        if (t.tag === 22) {
          if (a = t.alternate, t.memoizedState !== null) {
            a !== null && a.memoizedState === null && l && go(a), ls(l);
            continue;
          } else if (a !== null && a.memoizedState !== null) {
            l && yh(t), ls(l);
            continue;
          }
        }
        a = t.child, (t.subtreeFlags & e) !== 0 && a !== null ? (a.return = t, ie = a) : (l && bh(t), ls(l));
      }
    }
    Ue = null;
  }
  function ls(t) {
    for (; ie !== null; ) {
      var e = ie, l = t, a = e.alternate, n = e.flags;
      switch (e.tag) {
        case 0:
        case 11:
        case 15:
          break;
        case 1:
          if ((n & 1024) !== 0 && a !== null) {
            l = void 0, n = a.memoizedProps, a = a.memoizedState;
            var i = e.stateNode;
            try {
              var c = Va(
                e.type,
                n
              );
              l = i.getSnapshotBeforeUpdate(
                c,
                a
              ), i.__reactInternalSnapshotBeforeUpdate = l;
            } catch (r) {
              Ht(e, e.return, r);
            }
          }
          break;
        case 3:
          if ((n & 1024) !== 0) {
            if (a = e.stateNode.containerInfo, l = a.nodeType, l === 9)
              $o(a);
            else if (l === 1)
              switch (a.nodeName) {
                case "HEAD":
                case "HTML":
                case "BODY":
                  $o(a);
                  break;
                default:
                  a.textContent = "";
              }
          }
          break;
        case 5:
        case 26:
        case 27:
        case 6:
        case 4:
        case 17:
          break;
        case 30:
          l && a !== null && (l = Dl(
            a.memoizedProps,
            a.stateNode
          ), n = e.memoizedProps, n = Rl(n.default, n.update), n !== "none" && xn(
            a,
            l,
            n,
            a.memoizedState = [],
            !0
          ));
          break;
        default:
          if ((n & 1024) !== 0) throw Error(u(163));
      }
      if (a = e.sibling, a !== null) {
        a.return = e.return, ie = a;
        break;
      }
      ie = e.return;
    }
  }
  function zh(t, e, l) {
    var a = l.flags;
    switch (l.tag) {
      case 0:
      case 11:
      case 15:
        bl(t, l), a & 4 && Ni(5, l);
        break;
      case 1:
        if (bl(t, l), a & 4)
          if (t = l.stateNode, e === null)
            try {
              t.componentDidMount();
            } catch (c) {
              Ht(l, l.return, c);
            }
          else {
            var n = Va(
              l.type,
              e.memoizedProps
            );
            e = e.memoizedState;
            try {
              t.componentDidUpdate(
                n,
                e,
                t.__reactInternalSnapshotBeforeUpdate
              );
            } catch (c) {
              Ht(
                l,
                l.return,
                c
              );
            }
          }
        a & 64 && dh(l), a & 512 && gl(l, l.return);
        break;
      case 3:
        if (bl(t, l), a & 64 && (t = l.updateQueue, t !== null)) {
          if (e = null, l.child !== null)
            switch (l.child.tag) {
              case 27:
              case 5:
                e = l.child.stateNode;
                break;
              case 1:
                e = l.child.stateNode;
            }
          try {
            ed(t, e);
          } catch (c) {
            Ht(l, l.return, c);
          }
        }
        break;
      case 27:
        e === null && a & 4 && vh(l);
      case 26:
      case 5:
        bl(t, l), e === null && a & 4 && co(l), a & 512 && gl(l, l.return);
        break;
      case 12:
        bl(t, l);
        break;
      case 31:
        bl(t, l), a & 4 && jh(t, l);
        break;
      case 13:
        bl(t, l), a & 4 && Mh(t, l), a & 64 && (t = l.memoizedState, t !== null && (t = t.dehydrated, t !== null && (l = Cv.bind(
          null,
          l
        ), dy(t, l))));
        break;
      case 22:
        if (a = l.memoizedState !== null || ne, !a) {
          var i = e !== null && e.memoizedState !== null || Rt;
          e = ne, n = Rt, ne = a, (Rt = i) && !n ? (a = 2, (l.subtreeFlags & 8772) !== 0 && (a |= 1), ul(
            t,
            l,
            a
          )) : bl(t, l), ne = e, Rt = n;
        }
        break;
      case 30:
        bl(t, l), a & 512 && gl(l, l.return);
        break;
      case 7:
        a & 512 && gl(l, l.return);
      default:
        bl(t, l);
    }
  }
  function bo(t, e) {
    for (t = t.child; t !== null; )
      Th(t, e), t = t.sibling;
  }
  function Th(t, e) {
    switch (t.tag) {
      case 5:
      case 26:
        try {
          var l = t.stateNode;
          if (e) {
            var a = l.style;
            typeof a.setProperty == "function" ? a.setProperty("display", "none", "important") : a.display = "none";
          } else {
            var n = t.stateNode, i = t.memoizedProps.style, c = i != null && i.hasOwnProperty("display") ? i.display : null;
            n.style.display = c == null || typeof c == "boolean" ? "" : ("" + c).trim();
          }
        } catch (v) {
          Ht(t, t.return, v);
        }
        _o(t, e);
        break;
      case 6:
        try {
          t.stateNode.nodeValue = e ? "" : t.memoizedProps, At = !0;
        } catch (v) {
          Ht(t, t.return, v);
        }
        break;
      case 18:
        try {
          var r = t.stateNode;
          e ? ym(r, !0) : ym(t.stateNode, !1);
        } catch (v) {
          Ht(t, t.return, v);
        }
        break;
      case 22:
      case 23:
        t.memoizedState === null && bo(t, e);
        break;
      default:
        bo(t, e);
    }
  }
  function _o(t, e) {
    if (t.subtreeFlags & 67108864)
      for (t = t.child; t !== null; ) {
        t: {
          var l = t, a = e;
          switch (l.tag) {
            case 4:
              Th(l, a);
              break t;
            case 22:
              l.memoizedState === null && _o(l, a);
              break t;
            default:
              _o(l, a);
          }
        }
        t = t.sibling;
      }
  }
  function Oh(t) {
    var e = t.alternate;
    e !== null && (t.alternate = null, Oh(e)), t.child = null, t.deletions = null, t.sibling = null, t.tag === 5 && (e = t.stateNode, e !== null && su(e)), t.stateNode = null, t.return = null, t.dependencies = null, t.memoizedProps = null, t.memoizedState = null, t.pendingProps = null, t.stateNode = null, t.updateQueue = null;
  }
  var Vt = null, Oe = !1;
  function nl(t, e, l) {
    for (l = l.child; l !== null; )
      Nh(t, e, l), l = l.sibling;
  }
  function Nh(t, e, l) {
    if (se && typeof se.onCommitFiberUnmount == "function")
      try {
        se.onCommitFiberUnmount(Nl, l);
      } catch {
      }
    switch (l.tag) {
      case 26:
        Rt || de(l, e), nl(
          t,
          e,
          l
        ), l.memoizedState ? l.memoizedState.count-- : l.stateNode && !Rt && (l = l.stateNode, l.parentNode.removeChild(l));
        break;
      case 27:
        Rt || de(l, e), ji(l);
        var a = Vt, n = Oe;
        va(l.type) && (Vt = l.stateNode, Oe = !1), nl(
          t,
          e,
          l
        ), Cm(
          l.stateNode,
          l.type,
          l.memoizedProps
        ), Vt = a, Oe = n;
        break;
      case 5:
        Rt || de(l, e), ji(l);
      case 6:
        if (l.tag === 6 && ji(l), a = Vt, n = Oe, Vt = null, nl(
          t,
          e,
          l
        ), Vt = a, Oe = n, Vt !== null)
          if (Oe)
            try {
              (Vt.nodeType === 9 ? Vt.body : Vt.nodeName === "HTML" ? Vt.ownerDocument.body : Vt).removeChild(l.stateNode), At = !0;
            } catch (i) {
              Ht(
                l,
                e,
                i
              );
            }
          else
            try {
              Vt.removeChild(l.stateNode), At = !0;
            } catch (i) {
              Ht(
                l,
                e,
                i
              );
            }
        break;
      case 18:
        Vt !== null && (Oe ? (t = Vt, vm(
          t.nodeType === 9 ? t.body : t.nodeName === "HTML" ? t.ownerDocument.body : t,
          l.stateNode
        ), Vn(t)) : vm(Vt, l.stateNode));
        break;
      case 4:
        a = Vt, n = Oe, Vt = l.stateNode.containerInfo, Oe = !0, nl(
          t,
          e,
          l
        ), Vt = a, Oe = n;
        break;
      case 0:
      case 11:
      case 14:
      case 15:
        oa(2, l, e), Rt || oa(4, l, e), nl(
          t,
          e,
          l
        );
        break;
      case 1:
        Rt || (de(l, e), a = l.stateNode, typeof a.componentWillUnmount == "function" && hh(
          l,
          e,
          a
        )), nl(
          t,
          e,
          l
        );
        break;
      case 21:
        nl(
          t,
          e,
          l
        );
        break;
      case 22:
        Rt = (a = Rt) || l.memoizedState !== null, nl(
          t,
          e,
          l
        ), Rt = a;
        break;
      case 30:
        de(l, e), nl(
          t,
          e,
          l
        );
        break;
      case 7:
        Rt || de(l, e), nl(
          t,
          e,
          l
        );
        break;
      default:
        nl(
          t,
          e,
          l
        );
    }
  }
  function jh(t, e) {
    if (e.memoizedState === null && (t = e.alternate, t !== null && (t = t.memoizedState, t !== null))) {
      t = t.dehydrated;
      try {
        Vn(t);
      } catch (l) {
        Ht(e, e.return, l);
      }
    }
  }
  function Mh(t, e) {
    if (e.memoizedState === null && (t = e.alternate, t !== null && (t = t.memoizedState, t !== null && (t = t.dehydrated, t !== null))))
      try {
        Vn(t);
      } catch (l) {
        Ht(e, e.return, l);
      }
  }
  function bv(t) {
    switch (t.tag) {
      case 31:
      case 13:
      case 19:
        var e = t.stateNode;
        return e === null && (e = t.stateNode = new xh()), e;
      case 22:
        return t = t.stateNode, e = t._retryCache, e === null && (e = t._retryCache = new xh()), e;
      default:
        throw Error(u(435, t.tag));
    }
  }
  function as(t, e) {
    var l = bv(t);
    e.forEach(function(a) {
      if (!l.has(a)) {
        l.add(a);
        var n = Dv.bind(null, t, a);
        a.then(n, n);
      }
    });
  }
  function Se(t, e, l) {
    var a = e.deletions;
    if (a !== null)
      for (var n = 0; n < a.length; n++) {
        var i = a[n], c = t, r = e, v = r;
        t: for (; v !== null; ) {
          switch (v.tag) {
            case 27:
              if (va(v.type)) {
                Vt = v.stateNode, Oe = !1;
                break t;
              }
              break;
            case 5:
              Vt = v.stateNode, Oe = !1;
              break t;
            case 3:
            case 4:
              Vt = v.stateNode.containerInfo, Oe = !0;
              break t;
          }
          v = v.return;
        }
        if (Vt === null) throw Error(u(160));
        Nh(c, r, i), Vt = null, Oe = !1, c = i.alternate, c !== null && (c.return = null), i.return = null;
      }
    if (e.subtreeFlags & 13886)
      for (e = e.child; e !== null; )
        Ah(e, t, l), e = e.sibling;
  }
  var il = null;
  function Ah(t, e, l) {
    var a = t.alternate, n = t.flags;
    switch (t.tag) {
      case 0:
      case 11:
      case 14:
      case 15:
        if (n & 4 && (a = t.updateQueue, a = a !== null ? a.events : null, a !== null))
          for (var i = 0; i < a.length; i++) {
            var c = a[i];
            c.ref.impl = c.nextImpl;
          }
        Se(e, t, l), be(t), n & 4 && (oa(3, t, t.return), Ni(3, t), oa(5, t, t.return));
        break;
      case 1:
        Se(e, t, l), be(t), n & 512 && (Rt || a === null || de(a, a.return)), n & 64 && ne && (t = t.updateQueue, t !== null && (e = t.callbacks, e !== null && (l = t.shared.hiddenCallbacks, t.shared.hiddenCallbacks = l === null ? e : l.concat(e))));
        break;
      case 26:
        if (i = il, Se(e, t, l), be(t), n & 512 && (Rt || a === null || de(a, a.return)), n & 4)
          if (n = a !== null ? a.memoizedState : null, l = t.memoizedState, a === null)
            if (l === null)
              if (t.stateNode === null)
                if (ne)
                  t.stateNode = hm(
                    t.type,
                    t.memoizedProps,
                    e.containerInfo,
                    t
                  );
                else {
                  t: {
                    e = t.type, l = t.memoizedProps, n = i.ownerDocument || i;
                    e: switch (e) {
                      case "title":
                        a = n.getElementsByTagName("title")[0], (!a || a[ei] || a[ce] || a.namespaceURI === "http://www.w3.org/2000/svg" || a.hasAttribute("itemprop")) && (a = n.createElement(e), n.head.insertBefore(
                          a,
                          n.querySelector("head > title")
                        )), he(a, e, l), a[ce] = t, le(a), e = a;
                        break t;
                      case "link":
                        if (i = qm(
                          "link",
                          "href",
                          n
                        ).get(e + (l.href || ""))) {
                          for (c = 0; c < i.length; c++)
                            if (a = i[c], a.getAttribute("href") === (l.href == null || l.href === "" ? null : l.href) && a.getAttribute("rel") === (l.rel == null ? null : l.rel) && a.getAttribute("title") === (l.title == null ? null : l.title) && a.getAttribute("crossorigin") === (l.crossOrigin == null ? null : l.crossOrigin)) {
                              i.splice(c, 1);
                              break e;
                            }
                        }
                        a = n.createElement(e), he(a, e, l), n.head.appendChild(a);
                        break;
                      case "meta":
                        if (i = qm(
                          "meta",
                          "content",
                          n
                        ).get(e + (l.content || ""))) {
                          for (c = 0; c < i.length; c++)
                            if (a = i[c], a.getAttribute("content") === (l.content == null ? null : "" + l.content) && a.getAttribute("name") === (l.name == null ? null : l.name) && a.getAttribute("property") === (l.property == null ? null : l.property) && a.getAttribute("http-equiv") === (l.httpEquiv == null ? null : l.httpEquiv) && a.getAttribute("charset") === (l.charSet == null ? null : l.charSet)) {
                              i.splice(c, 1);
                              break e;
                            }
                        }
                        a = n.createElement(e), he(a, e, l), n.head.appendChild(a);
                        break;
                      default:
                        throw Error(u(468, e));
                    }
                    a[ce] = t, le(a), e = a;
                  }
                  t.stateNode = e;
                }
              else
                ne || ir(i, t.type, t.stateNode);
            else
              t.stateNode = wm(
                i,
                l,
                t.memoizedProps
              );
          else
            n !== l ? (n === null ? (e = a.stateNode, e === null || Rt || e.parentNode.removeChild(e)) : n.count--, l === null ? ne || ir(i, t.type, t.stateNode) : wm(i, l, t.memoizedProps)) : l === null && t.stateNode !== null && oo(
              t,
              t.memoizedProps,
              a.memoizedProps
            );
        break;
      case 27:
        Se(e, t, l), be(t), n & 512 && (Rt || a === null || de(a, a.return)), a !== null && n & 4 && oo(
          t,
          t.memoizedProps,
          a.memoizedProps
        );
        break;
      case 5:
        if (i = pl, pl = !1, Se(e, t, l), pl = i, be(t), n & 512 && (Rt || a === null || de(a, a.return)), t.flags & 32) {
          e = t.stateNode;
          try {
            nn(e, ""), At = !0;
          } catch (C) {
            Ht(t, t.return, C);
          }
        }
        n & 4 && t.stateNode != null && (e = t.memoizedProps, oo(
          t,
          e,
          a !== null ? a.memoizedProps : e
        )), n & 1024 && (po = !0);
        break;
      case 6:
        if (Se(e, t, l), be(t), n & 4) {
          if (t.stateNode === null)
            throw Error(u(162));
          e = t.memoizedProps, l = t.stateNode;
          try {
            l.nodeValue = e, At = !0;
          } catch (C) {
            Ht(t, t.return, C);
          }
        }
        break;
      case 3:
        if (At = !1, ps = null, i = il, il = Bi(e.containerInfo), Se(e, t, l), il = i, be(t), n & 4 && a !== null && a.memoizedState.isDehydrated)
          try {
            Vn(e.containerInfo);
          } catch (C) {
            Ht(t, t.return, C);
          }
        po && (po = !1, Ch(t)), At = !1;
        break;
      case 4:
        n = pl, pl = ne, a = Wr(), i = il, il = Bi(
          t.stateNode.containerInfo
        ), Se(e, t, l), be(t), il = i, At && Mi && (es = !0), At = a, pl = n;
        break;
      case 12:
        Se(e, t, l), be(t);
        break;
      case 31:
        Se(e, t, l), be(t), n & 4 && (e = t.updateQueue, e !== null && (t.updateQueue = null, as(t, e)));
        break;
      case 13:
        Se(e, t, l), be(t), t.child.flags & 8192 && t.memoizedState !== null != (a !== null && a.memoizedState !== null) && (us = ve()), n & 4 && (e = t.updateQueue, e !== null && (t.updateQueue = null, as(t, e)));
        break;
      case 22:
        i = t.memoizedState !== null, c = a !== null && a.memoizedState !== null;
        var r = ne, v = Rt, z = pl;
        ne = r || i, pl = z || i, Rt = v || c, Se(e, t, l), Rt = v, pl = z, ne = r, be(t), n & 8192 && (e = t.stateNode, e._visibility = i ? e._visibility & -2 : e._visibility | 1, !i || a === null || c || ne || Rt || (e = c || Rt, l = ne, a = Rt, ne = i || ne, Rt = e, ra(t, 2), ne = l, Rt = a), !i && pl || bo(t, i)), n & 4 && (e = t.updateQueue, e !== null && (l = e.retryQueue, l !== null && (e.retryQueue = null, as(t, l))));
        break;
      case 19:
        Se(e, t, l), be(t), n & 4 && (e = t.updateQueue, e !== null && (t.updateQueue = null, as(t, e)));
        break;
      case 30:
        n & 512 && (Rt || a === null || de(a, a.return)), n = Wr(), i = Mi, c = (l & 335544064) === l, r = t.memoizedProps, Mi = c && Rl(
          r.default,
          r.update
        ) !== "none", Se(e, t, l), be(t), c && a !== null && At && (t.flags |= 4), Mi = i, At = n;
        break;
      case 21:
        break;
      case 7:
        n & 512 && (Rt || a === null || de(a, a.return)), a && a.stateNode !== null && (a.stateNode._fragmentFiber = t);
      default:
        Se(e, t, l), be(t);
    }
  }
  function be(t) {
    var e = t.flags;
    if (e & 2) {
      try {
        for (var l, a = t.return; a !== null; ) {
          if (gh(a)) {
            l = a;
            break;
          }
          a = a.return;
        }
        a = null;
        for (var n = t.return; n !== null; ) {
          if (so(n)) {
            var i = n.stateNode;
            a === null ? a = [i] : a.push(i);
          }
          if (uo(n)) break;
          n = n.return;
        }
        var c = a;
        if (l == null) throw Error(u(160));
        switch (l.tag) {
          case 27:
            var r = l.stateNode, v = ro(t);
            Fu(
              t,
              v,
              r,
              c
            );
            break;
          case 5:
            var z = l.stateNode;
            l.flags & 32 && (nn(z, ""), l.flags &= -33);
            var C = ro(t);
            Fu(
              t,
              C,
              z,
              c
            );
            break;
          case 3:
          case 4:
            var w = l.stateNode.containerInfo, E = ro(t);
            fo(
              t,
              E,
              w,
              c
            );
            break;
          default:
            throw Error(u(161));
        }
      } catch (M) {
        Ht(t, t.return, M);
      }
      t.flags &= -3;
    }
    e & 4096 && (t.flags &= -4097);
  }
  function Ch(t) {
    if (t.subtreeFlags & 1024)
      for (t = t.child; t !== null; ) {
        var e = t;
        Ch(e), e.tag === 5 && e.flags & 1024 && (e = e.stateNode, Yn = !0, e.reset(), Yn = !1), t = t.sibling;
      }
  }
  function zn(t, e) {
    if (e.subtreeFlags & 9270)
      for (e = e.child; e !== null; )
        Dh(e, t), e = e.sibling;
    else Eh(e);
  }
  function Dh(t, e) {
    var l = t.alternate;
    if (l === null) ho(t, !1);
    else
      switch (t.tag) {
        case 3:
          if (So = Sl = !1, ph(), zn(e, t), !Sl && !es) {
            if (t = vl, t !== null)
              for (var a = 0; a < t.length; a += 3) {
                l = t[a];
                var n = t[a + 1];
                Sm(l, t[a + 2]), l = l.ownerDocument.documentElement, l !== null && l.animate(
                  { opacity: [0, 0], pointerEvents: ["none", "none"] },
                  {
                    duration: 0,
                    fill: "forwards",
                    pseudoElement: "::view-transition-group(" + n + ")"
                  }
                );
              }
            t = e.containerInfo, t = t.nodeType === 9 ? t.documentElement : t.ownerDocument.documentElement, t !== null && t.style.viewTransitionName === "" && (t.style.viewTransitionName = "none", t.animate(
              { opacity: [0, 0], pointerEvents: ["none", "none"] },
              {
                duration: 0,
                fill: "forwards",
                pseudoElement: "::view-transition-group(root)"
              }
            ), t.animate(
              { width: [0, 0], height: [0, 0] },
              {
                duration: 0,
                fill: "forwards",
                pseudoElement: "::view-transition"
              }
            )), So = !0;
          }
          vl = null;
          break;
        case 5:
          zn(e, t);
          break;
        case 4:
          a = Sl, Sl = !1, zn(e, t), Sl && (es = !0), Sl = a;
          break;
        case 22:
          t.memoizedState === null && (l.memoizedState !== null ? ho(t, !1) : zn(e, t));
          break;
        case 30:
          a = Sl, n = ph(), Sl = !1, zn(e, t), Sl && (t.flags |= 4);
          var i = t.memoizedProps, c = t.stateNode;
          e = Dl(i, c), c = Dl(l.memoizedProps, c);
          var r = Rl(i.default, i.update);
          r === "none" ? e = !1 : (i = l.memoizedState, l.memoizedState = null, l = t.child, Te = 0, e = yo(
            t,
            l,
            e,
            c,
            r,
            i,
            !0
          ), Te !== (i === null ? 0 : i.length) && (t.flags |= 32)), (t.flags & 4) !== 0 && e ? (Cn(
            t,
            t.memoizedProps.onUpdate
          ), vl = n) : n !== null && (n.push.apply(n, vl), vl = n), Sl = (t.flags & 32) !== 0 ? !0 : a;
          break;
        default:
          zn(e, t);
      }
  }
  function bl(t, e) {
    if (e.subtreeFlags & 8772)
      for (e = e.child; e !== null; )
        zh(t, e.alternate, e), e = e.sibling;
  }
  function ra(t, e) {
    for (t = t.child; t !== null; ) {
      var l = t, a = e;
      switch (l.tag) {
        case 0:
        case 11:
        case 14:
        case 15:
          oa(4, l, l.return), ra(
            l,
            a
          );
          break;
        case 1:
          de(l, l.return);
          var n = l.stateNode;
          typeof n.componentWillUnmount == "function" && hh(
            l,
            l.return,
            n
          ), ra(
            l,
            a
          );
          break;
        case 27:
          (a & 2) !== 0 && Cm(
            l.stateNode,
            l.type,
            l.memoizedProps
          );
        case 5:
          de(l, l.return), l.tag !== 5 && l.tag !== 27 || ji(l), ra(
            l,
            a
          );
          break;
        case 6:
          ji(l);
          break;
        case 26:
          de(l, l.return), n = l.stateNode, l.memoizedState !== null || n === null || Rt || n.parentNode.removeChild(n), ra(
            l,
            a
          );
          break;
        case 22:
          l.memoizedState === null && ra(
            l,
            a
          );
          break;
        case 30:
          de(l, l.return), ra(
            l,
            a
          );
          break;
        case 7:
          de(l, l.return);
        default:
          ra(
            l,
            a
          );
      }
      t = t.sibling;
    }
  }
  function ul(t, e, l) {
    for (l = (e.subtreeFlags & 8772) !== 0 ? l : l & -2, e = e.child; e !== null; ) {
      var a = e.alternate, n = t, i = e, c = i.flags, r = (l & 1) !== 0;
      switch (i.tag) {
        case 0:
        case 11:
        case 15:
          ul(
            n,
            i,
            l
          ), Ni(4, i);
          break;
        case 1:
          if (ul(
            n,
            i,
            l
          ), a = i, n = a.stateNode, typeof n.componentDidMount == "function")
            try {
              n.componentDidMount();
            } catch (C) {
              Ht(a, a.return, C);
            }
          if (a = i, n = a.updateQueue, n !== null) {
            var v = a.stateNode;
            try {
              var z = n.shared.hiddenCallbacks;
              if (z !== null)
                for (n.shared.hiddenCallbacks = null, n = 0; n < z.length; n++)
                  td(z[n], v);
            } catch (C) {
              Ht(a, a.return, C);
            }
          }
          r && c & 64 && dh(i), gl(i, i.return);
          break;
        case 27:
          (l & 2) !== 0 && vh(i);
        case 5:
          i.tag !== 5 && i.tag !== 27 || mh(i), ul(
            n,
            i,
            l
          ), r && a === null && c & 4 && co(i), gl(i, i.return);
          break;
        case 6:
          mh(i);
          break;
        case 26:
          v = i.stateNode, i.memoizedState !== null || v === null || ne || ir(
            Bi(v.ownerDocument),
            i.type,
            v
          ), ul(
            n,
            i,
            l
          ), r && a === null && c & 4 && co(i), gl(i, i.return);
          break;
        case 12:
          ul(
            n,
            i,
            l
          );
          break;
        case 31:
          ul(
            n,
            i,
            l
          ), r && c & 4 && jh(n, i);
          break;
        case 13:
          ul(
            n,
            i,
            l
          ), r && c & 4 && Mh(n, i);
          break;
        case 22:
          i.memoizedState === null && ul(
            n,
            i,
            l
          ), gl(i, i.return);
          break;
        case 30:
          ul(
            n,
            i,
            l
          ), gl(i, i.return);
          break;
        case 7:
          gl(i, i.return);
        default:
          ul(
            n,
            i,
            l
          );
      }
      e = e.sibling;
    }
  }
  function Eo(t, e) {
    var l = null;
    t !== null && t.memoizedState !== null && t.memoizedState.cachePool !== null && (l = t.memoizedState.cachePool.pool), t = null, e.memoizedState !== null && e.memoizedState.cachePool !== null && (t = e.memoizedState.cachePool.pool), t !== l && (t != null && t.refCount++, l != null && mi(l));
  }
  function xo(t, e) {
    t = null, e.alternate !== null && (t = e.alternate.memoizedState.cache), e = e.memoizedState.cache, e !== t && (e.refCount++, t != null && mi(t));
  }
  function Ie(t, e, l, a) {
    var n = (l & 335544064) === l;
    if (e.subtreeFlags & (n ? 10262 : 10256))
      for (e = e.child; e !== null; )
        Rh(
          t,
          e,
          l,
          a
        ), e = e.sibling;
    else n && _h(e);
  }
  function Rh(t, e, l, a) {
    var n = (l & 335544064) === l;
    n && e.alternate === null && e.return !== null && e.return.alternate !== null && ts(e);
    var i = e.flags;
    switch (e.tag) {
      case 0:
      case 11:
      case 15:
        Ie(
          t,
          e,
          l,
          a
        ), i & 2048 && Ni(9, e);
        break;
      case 1:
        Ie(
          t,
          e,
          l,
          a
        );
        break;
      case 3:
        Ie(
          t,
          e,
          l,
          a
        ), n && So && (t = t.containerInfo, t = t.nodeType === 9 ? t.body : t.nodeName === "HTML" ? t.ownerDocument.body : t, t.style.viewTransitionName === "root" && (t.style.viewTransitionName = ""), t = t.ownerDocument.documentElement, t !== null && t.style.viewTransitionName === "none" && (t.style.viewTransitionName = "")), i & 2048 && (i = null, e.alternate !== null && (i = e.alternate.memoizedState.cache), e = e.memoizedState.cache, e !== i && (e.refCount++, i != null && mi(i)));
        break;
      case 12:
        if (i & 2048) {
          Ie(
            t,
            e,
            l,
            a
          ), i = e.stateNode;
          try {
            var c = e.memoizedProps, r = c.id, v = c.onPostCommit;
            typeof v == "function" && v(
              r,
              e.alternate === null ? "mount" : "update",
              i.passiveEffectDuration,
              -0
            );
          } catch (z) {
            Ht(e, e.return, z);
          }
        } else
          Ie(
            t,
            e,
            l,
            a
          );
        break;
      case 31:
        Ie(
          t,
          e,
          l,
          a
        );
        break;
      case 13:
        Ie(
          t,
          e,
          l,
          a
        );
        break;
      case 23:
        break;
      case 22:
        c = e.stateNode, r = e.alternate, e.memoizedState !== null ? (n && r !== null && r.memoizedState === null && ts(r), c._visibility & 2 ? Ie(
          t,
          e,
          l,
          a
        ) : Ai(
          t,
          e
        )) : (n && r !== null && r.memoizedState !== null && ts(e), c._visibility & 2 ? Ie(
          t,
          e,
          l,
          a
        ) : (c._visibility |= 2, Tn(
          t,
          e,
          l,
          a,
          (e.subtreeFlags & 10256) !== 0 || !1
        ))), i & 2048 && Eo(r, e);
        break;
      case 24:
        Ie(
          t,
          e,
          l,
          a
        ), i & 2048 && xo(e.alternate, e);
        break;
      case 30:
        n && (i = e.alternate, i !== null && (yl(i.child, !0), yl(e.child, !0))), Ie(
          t,
          e,
          l,
          a
        );
        break;
      default:
        Ie(
          t,
          e,
          l,
          a
        );
    }
  }
  function Tn(t, e, l, a, n) {
    for (n = n && ((e.subtreeFlags & 10256) !== 0 || !1), e = e.child; e !== null; ) {
      var i = t, c = e, r = l, v = a, z = c.flags;
      switch (c.tag) {
        case 0:
        case 11:
        case 15:
          Tn(
            i,
            c,
            r,
            v,
            n
          ), Ni(8, c);
          break;
        case 23:
          break;
        case 22:
          var C = c.stateNode;
          c.memoizedState !== null ? C._visibility & 2 ? Tn(
            i,
            c,
            r,
            v,
            n
          ) : Ai(
            i,
            c
          ) : (C._visibility |= 2, Tn(
            i,
            c,
            r,
            v,
            n
          )), n && z & 2048 && Eo(
            c.alternate,
            c
          );
          break;
        case 24:
          Tn(
            i,
            c,
            r,
            v,
            n
          ), n && z & 2048 && xo(c.alternate, c);
          break;
        default:
          Tn(
            i,
            c,
            r,
            v,
            n
          );
      }
      e = e.sibling;
    }
  }
  function Ai(t, e) {
    if (e.subtreeFlags & 10256)
      for (e = e.child; e !== null; ) {
        var l = t, a = e, n = a.flags;
        switch (a.tag) {
          case 22:
            Ai(l, a), n & 2048 && Eo(
              a.alternate,
              a
            );
            break;
          case 24:
            Ai(l, a), n & 2048 && xo(a.alternate, a);
            break;
          default:
            Ai(l, a);
        }
        e = e.sibling;
      }
  }
  var Qa = 8192;
  function Xa(t, e, l) {
    if (t.subtreeFlags & Qa)
      for (t = t.child; t !== null; )
        Uh(
          t,
          e,
          l
        ), t = t.sibling;
  }
  function Uh(t, e, l) {
    switch (t.tag) {
      case 26:
        Xa(
          t,
          e,
          l
        ), t.flags & Qa && (t.memoizedState !== null ? Oy(
          l,
          il,
          t.memoizedState,
          t.memoizedProps
        ) : (t = t.stateNode, (e & 335544128) === e && Ym(l, t)));
        break;
      case 5:
        Xa(
          t,
          e,
          l
        ), t.flags & Qa && (t = t.stateNode, (e & 335544128) === e && Ym(l, t));
        break;
      case 3:
      case 4:
        var a = il;
        il = Bi(t.stateNode.containerInfo), Xa(
          t,
          e,
          l
        ), il = a;
        break;
      case 22:
        t.memoizedState === null && (a = t.alternate, a !== null && a.memoizedState !== null ? (a = Qa, Qa = 16777216, Xa(
          t,
          e,
          l
        ), Qa = a) : Xa(
          t,
          e,
          l
        ));
        break;
      case 30:
        if ((t.flags & Qa) !== 0 && (a = t.memoizedProps.name, a != null && a !== "auto")) {
          var n = t.stateNode;
          n.paired = null, Ue === null && (Ue = /* @__PURE__ */ new Map()), Ue.set(a, n);
        }
        Xa(
          t,
          e,
          l
        );
        break;
      default:
        Xa(
          t,
          e,
          l
        );
    }
  }
  function Hh(t) {
    var e = t.alternate;
    if (e !== null && (t = e.child, t !== null)) {
      e.child = null;
      do
        e = t.sibling, t.sibling = null, t = e;
      while (t !== null);
    }
  }
  function Ci(t) {
    var e = t.deletions;
    if ((t.flags & 16) !== 0) {
      if (e !== null)
        for (var l = 0; l < e.length; l++) {
          var a = e[l];
          ie = a, qh(
            a,
            t
          );
        }
      Hh(t);
    }
    if (t.subtreeFlags & 10256)
      for (t = t.child; t !== null; )
        wh(t), t = t.sibling;
  }
  function wh(t) {
    switch (t.tag) {
      case 0:
      case 11:
      case 15:
        Ci(t), t.flags & 2048 && oa(9, t, t.return);
        break;
      case 3:
        Ci(t);
        break;
      case 12:
        Ci(t);
        break;
      case 22:
        var e = t.stateNode;
        t.memoizedState !== null && e._visibility & 2 && (t.return === null || t.return.tag !== 13) ? (e._visibility &= -3, ns(t)) : Ci(t);
        break;
      default:
        Ci(t);
    }
  }
  function ns(t) {
    var e = t.deletions;
    if ((t.flags & 16) !== 0) {
      if (e !== null)
        for (var l = 0; l < e.length; l++) {
          var a = e[l];
          ie = a, qh(
            a,
            t
          );
        }
      Hh(t);
    }
    for (t = t.child; t !== null; ) {
      switch (e = t, e.tag) {
        case 0:
        case 11:
        case 15:
          oa(8, e, e.return), ns(e);
          break;
        case 22:
          l = e.stateNode, l._visibility & 2 && (l._visibility &= -3, ns(e));
          break;
        default:
          ns(e);
      }
      t = t.sibling;
    }
  }
  function qh(t, e) {
    for (; ie !== null; ) {
      var l = ie;
      switch (l.tag) {
        case 0:
        case 11:
        case 15:
          oa(8, l, e);
          break;
        case 23:
        case 22:
          if (l.memoizedState !== null && l.memoizedState.cachePool !== null) {
            var a = l.memoizedState.cachePool.pool;
            a != null && a.refCount++;
          }
          break;
        case 24:
          mi(l.memoizedState.cache);
      }
      if (a = l.child, a !== null) a.return = l, ie = a;
      else
        t: for (l = t; ie !== null; ) {
          a = ie;
          var n = a.sibling, i = a.return;
          if (Oh(a), a === l) {
            ie = null;
            break t;
          }
          if (n !== null) {
            n.return = i, ie = n;
            break t;
          }
          ie = i;
        }
    }
  }
  var _v = {
    getCacheForType: function(t) {
      var e = oe(kt), l = e.data.get(t);
      return l === void 0 && (l = t(), e.data.set(t, l)), l;
    },
    cacheSignal: function() {
      return oe(kt).controller.signal;
    }
  }, Ev = typeof WeakMap == "function" ? WeakMap : Map, Dt = 0, Bt = null, _t = null, xt = 0, Ut = 0, He = null, fa = !1, On = !1, zo = !1, Vl = 0, Zt = 0, da = 0, Za = 0, is = 0, we = 0, Nn = 0, Di = null, Ne = null, To = !1, us = 0, Bh = 0, ss = 1 / 0, cs = null, ha = null, Qt = 0, sl = null, Ka = null, _l = 0, Oo = 0, No = null, Lh = null, jn = null, Mn = null, An = null, Ri = 0, os = null;
  function qe() {
    return (Dt & 2) !== 0 && xt !== 0 ? xt & -xt : et.T !== null ? qo() : Yr();
  }
  function Gh() {
    if (we === 0)
      if ((xt & 536870912) === 0 || St) {
        var t = za;
        za <<= 1, (za & 3932160) === 0 && (za = 262144), we = t;
      } else we = 536870912;
    return t = re.current, t !== null && (t.flags |= 32), we;
  }
  function Cn(t, e) {
    if (e != null) {
      var l = t.stateNode, a = l.ref;
      a === null && (a = l.ref = bm(
        Dl(t.memoizedProps, l)
      )), Mn === null && (Mn = []), Mn.push(e.bind(null, a));
    }
  }
  function je(t, e, l) {
    (t === Bt && (Ut === 2 || Ut === 9) || t.cancelPendingCommit !== null) && (Dn(t, 0), ma(
      t,
      xt,
      we,
      !1
    )), fl(t, l), ((Dt & 2) === 0 || t !== Bt) && (t === Bt && ((Dt & 2) === 0 && (Za |= l), Zt === 4 && ma(
      t,
      xt,
      we,
      !1
    )), El(t));
  }
  function Yh(t, e, l) {
    if ((Dt & 6) !== 0) throw Error(u(327));
    var a = !l && (e & 127) === 0 && (e & t.expiredLanes) === 0 || y(t, e), n = a ? Tv(t, e) : Mo(t, e, !0), i = a;
    do {
      if (n === 0) {
        On && !a && ma(t, e, 0, !1);
        break;
      } else {
        if (l = t.current.alternate, i && !xv(l)) {
          n = Mo(t, e, !1), i = !1;
          continue;
        }
        if (n === 2) {
          if (i = e, t.errorRecoveryDisabledLanes & i)
            var c = 0;
          else
            c = t.pendingLanes & -536870913, c = c !== 0 ? c : c & 536870912 ? 536870912 : 0;
          if (c !== 0) {
            e = c;
            t: {
              var r = t;
              n = Di;
              var v = r.current.memoizedState.isDehydrated;
              if (v && (Dn(r, c).flags |= 256), c = Mo(
                r,
                c,
                !1
              ), c !== 2 && c !== 6) {
                if (zo && !v) {
                  r.errorRecoveryDisabledLanes |= i, Za |= i, n = 4;
                  break t;
                }
                i = Ne, Ne = n, i !== null && (Ne === null ? Ne = i : Ne.push.apply(
                  Ne,
                  i
                ));
              }
              n = c;
            }
            if (i = !1, n !== 2) continue;
          }
        }
        if (n === 1) {
          Dn(t, 0), ma(t, e, 0, !0);
          break;
        }
        t: {
          switch (a = t, i = n, i) {
            case 0:
            case 1:
              throw Error(u(345));
            case 4:
              if ((e & 4194048) !== e && (e & 62914560) !== e)
                break;
            case 6:
              ma(
                a,
                e,
                we,
                !fa
              );
              break t;
            case 2:
              Ne = null;
              break;
            case 3:
            case 5:
              break;
            default:
              throw Error(u(329));
          }
          if ((e & 62914560) === e && (n = us + 300 - ve(), 10 < n)) {
            if (ma(
              a,
              e,
              we,
              !fa
            ), Ta(a, 0, !0) !== 0) break t;
            _l = e, a.timeoutHandle = ko(
              Vh.bind(
                null,
                a,
                l,
                Ne,
                cs,
                To,
                e,
                we,
                Za,
                Nn,
                fa,
                i,
                "Throttled",
                -0,
                0
              ),
              n
            );
            break t;
          }
          Vh(
            a,
            l,
            Ne,
            cs,
            To,
            e,
            we,
            Za,
            Nn,
            fa,
            i,
            null,
            -0,
            0
          );
        }
      }
      break;
    } while (!0);
    El(t);
  }
  function Vh(t, e, l, a, n, i, c, r, v, z, C, w, E, M) {
    t.timeoutHandle = -1;
    var k = e.subtreeFlags, tt = (i & 335544064) === i;
    if (w = null, (tt || k & 8192 || (k & 16785408) === 16785408) && (w = {
      stylesheets: null,
      count: 0,
      imgCount: 0,
      imgBytes: 0,
      suspenseyImages: [],
      waitingForImages: !0,
      waitingForViewTransition: !1,
      unsuspend: dl
    }, Ue = null, Uh(
      e,
      i,
      w
    ), tt && (k = w, tt = t.containerInfo, tt = (tt.nodeType === 9 ? tt : tt.ownerDocument).__reactViewTransition, tt != null && (k.count++, k.waitingForViewTransition = !0, k = Yi.bind(k), tt.finished.then(k, k))), k = (i & 62914560) === i ? us - ve() : (i & 4194048) === i ? Bh - ve() : 0, k = Ny(
      w,
      k
    ), k !== null)) {
      _l = i, t.cancelPendingCommit = k(
        Wh.bind(
          null,
          t,
          e,
          i,
          l,
          a,
          n,
          c,
          r,
          v,
          z,
          C,
          w,
          null,
          E,
          M
        )
      ), ma(t, i, c, !z);
      return;
    }
    Wh(
      t,
      e,
      i,
      l,
      a,
      n,
      c,
      r,
      v,
      z,
      C,
      w
    );
  }
  function xv(t) {
    for (var e = t; ; ) {
      var l = e.tag;
      if ((l === 0 || l === 11 || l === 15) && e.flags & 16384 && (l = e.updateQueue, l !== null && (l = l.stores, l !== null)))
        for (var a = 0; a < l.length; a++) {
          var n = l[a], i = n.getSnapshot;
          n = n.value;
          try {
            if (!De(i(), n)) return !1;
          } catch {
            return !1;
          }
        }
      if (l = e.child, e.subtreeFlags & 16384 && l !== null)
        l.return = e, e = l;
      else {
        if (e === t) break;
        for (; e.sibling === null; ) {
          if (e.return === null || e.return === t) return !0;
          e = e.return;
        }
        e.sibling.return = e.return, e = e.sibling;
      }
    }
    return !0;
  }
  function ma(t, e, l, a) {
    e = X(t, e), e &= ~is, e &= ~Za, t.suspendedLanes |= e, t.pingedLanes &= ~e, a && (t.warmLanes |= e), a = t.expirationTimes;
    for (var n = e; 0 < n; ) {
      var i = 31 - Pt(n), c = 1 << i;
      a[i] = -1, n &= ~c;
    }
    l !== 0 && Br(t, l, e);
  }
  function rs() {
    return (Dt & 6) === 0 ? (Ui(0), !1) : !0;
  }
  function jo() {
    if (_t !== null) {
      if (Ut === 0)
        var t = _t.return;
      else
        t = _t, wl = Ra = null, Hc(t), pn = null, yi = 0, t = _t;
      for (; t !== null; )
        fh(t.alternate, t), t = t.return;
      _t = null;
    }
  }
  function Dn(t, e) {
    var l = t.timeoutHandle;
    return l !== -1 && (t.timeoutHandle = -1, Jv(l)), l = t.cancelPendingCommit, l !== null && (t.cancelPendingCommit = null, l()), _l = 0, jo(), Bt = t, _t = l = Ul(t.current, null), xt = e, Ut = 0, He = null, fa = !1, On = y(t, e), zo = !1, Nn = we = is = Za = da = Zt = 0, Ne = Di = null, To = !1, Vl = X(t, e), pu(), l;
  }
  function Qh(t, e) {
    gt = null, et.H = Qu, e === yn || e === Mu ? (e = Wf(), Ut = 3) : e === Ec ? (e = Wf(), Ut = 4) : Ut = e === Wc ? 8 : e !== null && typeof e == "object" && typeof e.then == "function" ? 6 : 1, He = e, _t === null && (Zt = 1, Xu(
      t,
      Ze(e, t.current)
    ));
  }
  function Xh() {
    var t = re.current;
    return t === null ? !0 : (xt & 4194048) === xt ? ge === null : (xt & 62914560) === xt || (xt & 536870912) !== 0 ? t === ge : !1;
  }
  function Zh() {
    var t = et.H;
    return et.H = Qu, t === null ? Qu : t;
  }
  function Kh() {
    var t = et.A;
    return et.A = _v, t;
  }
  function fs() {
    Zt = 4, fa || (xt & 4194048) !== xt && re.current !== null || (On = !0), (da & 134217727) === 0 && (Za & 134217727) === 0 || Bt === null || ma(
      Bt,
      xt,
      we,
      !1
    );
  }
  function Mo(t, e, l) {
    var a = Dt;
    Dt |= 2;
    var n = Zh(), i = Kh();
    (Bt !== t || xt !== e) && (cs = null, Dn(t, e)), e = !1;
    var c = Zt;
    t: do
      try {
        if (Ut !== 0 && _t !== null) {
          var r = _t, v = He;
          switch (Ut) {
            case 8:
              jo(), c = 6;
              break t;
            case 3:
            case 2:
            case 9:
            case 6:
              re.current === null && (e = !0);
              var z = Ut;
              if (Ut = 0, He = null, Rn(t, r, v, z), l && On) {
                c = 0;
                break t;
              }
              break;
            default:
              z = Ut, Ut = 0, He = null, Rn(t, r, v, z);
          }
        }
        zv(), c = Zt;
        break;
      } catch (C) {
        Qh(t, C);
      }
    while (!0);
    return e && t.shellSuspendCounter++, wl = Ra = null, Dt = a, et.H = n, et.A = i, _t === null && (Bt = null, xt = 0, pu()), c;
  }
  function zv() {
    for (; _t !== null; ) Jh(_t);
  }
  function Tv(t, e) {
    var l = Dt;
    Dt |= 2;
    var a = Zh(), n = Kh();
    Bt !== t || xt !== e ? (cs = null, ss = ve() + 500, Dn(t, e)) : On = y(
      t,
      e
    );
    t: do
      try {
        if (Ut !== 0 && _t !== null) {
          e = _t;
          var i = He;
          e: switch (Ut) {
            case 1:
              Ut = 0, He = null, Rn(t, e, i, 1);
              break;
            case 2:
            case 9:
              if (kf(i)) {
                Ut = 0, He = null, kh(e);
                break;
              }
              e = function() {
                Ut !== 2 && Ut !== 9 || Bt !== t || (Ut = 7), El(t);
              }, i.then(e, e);
              break t;
            case 3:
              Ut = 7;
              break t;
            case 4:
              Ut = 5;
              break t;
            case 7:
              kf(i) ? (Ut = 0, He = null, kh(e)) : (Ut = 0, He = null, Rn(t, e, i, 7));
              break;
            case 5:
              var c = null;
              switch (_t.tag) {
                case 26:
                  c = _t.memoizedState;
                case 5:
                case 27:
                  var r = _t;
                  if (c ? Lm(c) : r.stateNode.complete) {
                    Ut = 0, He = null;
                    var v = r.sibling;
                    if (v !== null) _t = v;
                    else {
                      var z = r.return;
                      z !== null ? (_t = z, ds(z)) : _t = null;
                    }
                    break e;
                  }
              }
              Ut = 0, He = null, Rn(t, e, i, 5);
              break;
            case 6:
              Ut = 0, He = null, Rn(t, e, i, 6);
              break;
            case 8:
              jo(), Zt = 6;
              break t;
            default:
              throw Error(u(462));
          }
        }
        Ov();
        break;
      } catch (C) {
        Qh(t, C);
      }
    while (!0);
    return wl = Ra = null, et.H = a, et.A = n, Dt = l, _t !== null ? 0 : (Bt = null, xt = 0, pu(), Zt);
  }
  function Ov() {
    for (; _t !== null && !tu(); )
      Jh(_t);
  }
  function Jh(t) {
    var e = oh(t.alternate, t, Vl);
    t.memoizedProps = t.pendingProps, e === null ? ds(t) : _t = e;
  }
  function kh(t) {
    var e = t, l = e.alternate;
    switch (e.tag) {
      case 15:
      case 0:
        e = lh(
          l,
          e,
          e.pendingProps,
          e.type,
          void 0,
          xt
        );
        break;
      case 11:
        e = lh(
          l,
          e,
          e.pendingProps,
          e.type.render,
          e.ref,
          xt
        );
        break;
      case 5:
        Hc(e);
        var a = e;
        a === ae && (St ? (zu(a), a.tag === 5 && a.stateNode != null && (Lt = a.stateNode)) : (zu(a), St = !0));
      default:
        fh(l, e), e = _t = qf(e, Vl), e = oh(l, e, Vl);
    }
    t.memoizedProps = t.pendingProps, e === null ? ds(t) : _t = e;
  }
  function Rn(t, e, l, a) {
    wl = Ra = null, Hc(e), pn = null, yi = 0;
    var n = e.return;
    try {
      if (hv(
        t,
        n,
        e,
        l,
        xt
      )) {
        Zt = 1, Xu(
          t,
          Ze(l, t.current)
        ), _t = null;
        return;
      }
    } catch (i) {
      if (n !== null) throw _t = n, i;
      Zt = 1, Xu(
        t,
        Ze(l, t.current)
      ), _t = null;
      return;
    }
    e.flags & 32768 ? (St || a === 1 ? t = !0 : On || (xt & 536870912) !== 0 ? t = !1 : (fa = t = !0, (a === 2 || a === 9 || a === 3 || a === 6) && (a = re.current, a !== null && a.tag === 13 && (a.flags |= 16384))), Ih(e, t)) : ds(e);
  }
  function ds(t) {
    var e = t;
    do {
      if ((e.flags & 32768) !== 0) {
        Ih(
          e,
          fa
        );
        return;
      }
      t = e.return;
      var l = yv(
        e.alternate,
        e,
        Vl
      );
      if (l !== null) {
        _t = l;
        return;
      }
      if (e = e.sibling, e !== null) {
        _t = e;
        return;
      }
      _t = e = t;
    } while (e !== null);
    Zt === 0 && (Zt = 5);
  }
  function Ih(t, e) {
    do {
      var l = pv(t.alternate, t);
      if (l !== null) {
        l.flags &= 32767, _t = l;
        return;
      }
      if (l = t.return, l !== null && (l.flags |= 32768, l.subtreeFlags = 0, l.deletions = null), !e && (t = t.sibling, t !== null)) {
        _t = t;
        return;
      }
      _t = t = l;
    } while (t !== null);
    Zt = 6, _t = null;
  }
  function Wh(t, e, l, a, n, i, c, r, v, z, C, w) {
    t.cancelPendingCommit = null;
    do
      hs();
    while (Qt !== 0);
    if ((Dt & 6) !== 0) throw Error(u(327));
    if (e !== null) {
      if (e === t.current) throw Error(u(177));
      t === Bt && (_t = Bt = null, xt = 0), Ka = e, sl = t, _l = l, No = n, Lh = a, Nv(
        t,
        e,
        l,
        c,
        r,
        v,
        w
      );
    }
  }
  function Nv(t, e, l, a, n, i, c) {
    var r = e.lanes | e.childLanes;
    if (Oo = r, r |= oc, Bs(
      t,
      l,
      r,
      a,
      n,
      i
    ), Mn = null, (l & 335544064) === l ? (An = ev(t), a = 10262) : (An = null, a = 10256), (e.subtreeFlags & a) !== 0 || (e.flags & a) !== 0 ? (t.callbackNode = null, t.callbackPriority = 0, Rv(Ea, function() {
      return Ro(), null;
    })) : (t.callbackNode = null, t.callbackPriority = 0), $u = !1, a = (e.flags & 13878) !== 0, (e.subtreeFlags & 13878) !== 0 || a) {
      a = et.T, et.T = null, n = dt.p, dt.p = 2, i = Dt, Dt |= 4;
      try {
        Sv(t, e, l);
      } finally {
        Dt = i, dt.p = n, et.T = a;
      }
    }
    Qt = 1, $u ? jn = Pv(
      c,
      t.containerInfo,
      An,
      Ao,
      Co,
      Mv,
      Do,
      Ro,
      jv
    ) : (Ao(), Co(), Do());
  }
  function jv(t) {
    if (Qt !== 0) {
      var e = sl.onRecoverableError;
      e(t, { componentStack: null });
    }
  }
  function Mv() {
    Qt === 3 && (Qt = 0, Dh(Ka, sl), Qt = 4);
  }
  function Ao() {
    if (Qt === 1) {
      Qt = 0;
      var t = sl, e = Ka, l = _l, a = (e.flags & 13878) !== 0;
      if ((e.subtreeFlags & 13878) !== 0 || a) {
        a = et.T, et.T = null;
        var n = dt.p;
        dt.p = 2;
        var i = Dt;
        Dt |= 4;
        try {
          Mi = es = !1, Ah(e, t, l), l = Zo;
          var c = Nf(t.containerInfo), r = l.focusedElem, v = l.selectionRange;
          if (c !== r && r && r.ownerDocument && Of(
            r.ownerDocument.documentElement,
            r
          )) {
            if (v !== null && nc(r)) {
              var z = v.start, C = v.end;
              if (C === void 0 && (C = z), "selectionStart" in r)
                r.selectionStart = z, r.selectionEnd = Math.min(
                  C,
                  r.value.length
                );
              else {
                var w = r.ownerDocument || document, E = w && w.defaultView || window;
                if (E.getSelection) {
                  var M = E.getSelection(), k = r.textContent.length, tt = Math.min(v.start, k), vt = v.end === void 0 ? tt : Math.min(v.end, k);
                  !M.extend && tt > vt && (c = vt, vt = tt, tt = c);
                  var x = Tf(
                    r,
                    tt
                  ), b = Tf(
                    r,
                    vt
                  );
                  if (x && b && (M.rangeCount !== 1 || M.anchorNode !== x.node || M.anchorOffset !== x.offset || M.focusNode !== b.node || M.focusOffset !== b.offset)) {
                    var O = w.createRange();
                    O.setStart(x.node, x.offset), M.removeAllRanges(), tt > vt ? (M.addRange(O), M.extend(b.node, b.offset)) : (O.setEnd(b.node, b.offset), M.addRange(O));
                  }
                }
              }
            }
            for (w = [], M = r; M = M.parentNode; )
              M.nodeType === 1 && w.push({
                element: M,
                left: M.scrollLeft,
                top: M.scrollTop
              });
            for (typeof r.focus == "function" && r.focus(), r = 0; r < w.length; r++) {
              var H = w[r];
              H.element.scrollLeft = H.left, H.element.scrollTop = H.top;
            }
          }
          Yn = !!Xo, Zo = Xo = null;
        } finally {
          Dt = i, dt.p = n, et.T = a;
        }
      }
      t.current = e, Qt = 2;
    }
  }
  function Co() {
    if (Qt === 2) {
      Qt = 0;
      var t = sl, e = Ka, l = (e.flags & 8772) !== 0;
      if ((e.subtreeFlags & 8772) !== 0 || l) {
        l = et.T, et.T = null;
        var a = dt.p;
        dt.p = 2;
        var n = Dt;
        Dt |= 4;
        try {
          zh(t, e.alternate, e);
        } finally {
          Dt = n, dt.p = a, et.T = l;
        }
      }
      Qt = 3;
    }
  }
  function Do() {
    if (Qt === 4 || Qt === 3) {
      Qt = 0;
      var t = jn;
      jn = null, eu();
      var e = sl, l = Ka, a = _l, n = Lh, i = (a & 335544064) === a ? 10262 : 10256;
      if ((l.subtreeFlags & i) !== 0 || (l.flags & i) !== 0 ? Qt = 5 : (Qt = 0, Ka = sl = null, Fh(e, e.pendingLanes)), i = e.pendingLanes, i === 0 && (ha = null), Gs(a), l = l.stateNode, se && typeof se.onCommitFiberRoot == "function")
        try {
          se.onCommitFiberRoot(
            Nl,
            l,
            void 0,
            (l.current.flags & 128) === 128
          );
        } catch {
        }
      if (n !== null) {
        l = et.T, i = dt.p, dt.p = 2, et.T = null;
        try {
          for (var c = e.onRecoverableError, r = 0; r < n.length; r++) {
            var v = n[r];
            c(v.value, {
              componentStack: v.stack
            });
          }
        } finally {
          et.T = l, dt.p = i;
        }
      }
      if (n = Mn, c = An, An = null, n !== null && (Mn = null, c === null && (c = []), t !== null))
        for (v = 0; v < n.length; v++)
          l = (0, n[v])(
            c
          ), l !== void 0 && t.finished.finally(l);
      (_l & 3) !== 0 && hs(), El(e), i = e.pendingLanes, (a & 261930) !== 0 && (i & 42) !== 0 ? e === os ? Ri++ : (Ri = 0, os = e) : (Ri = 0, os = null), Ui(0);
    }
  }
  function Fh(t, e) {
    (t.pooledCacheLanes &= e) === 0 && (e = t.pooledCache, e != null && (t.pooledCache = null, mi(e)));
  }
  function hs() {
    return jn !== null && (jn.skipTransition(), jn = null), Ao(), Co(), Do(), Ro();
  }
  function Ro() {
    if (Qt !== 5) return !1;
    var t = sl, e = Oo;
    Oo = 0;
    var l = Gs(_l), a = et.T, n = dt.p;
    try {
      dt.p = 32 > l ? 32 : l, et.T = null, l = No, No = null;
      var i = sl, c = _l;
      if (Qt = 0, Ka = sl = null, _l = 0, (Dt & 6) !== 0) throw Error(u(331));
      var r = Dt;
      if (Dt |= 4, wh(i.current), Rh(
        i,
        i.current,
        c,
        l
      ), Dt = r, Ui(0, !1), se && typeof se.onPostCommitFiberRoot == "function")
        try {
          se.onPostCommitFiberRoot(Nl, i);
        } catch {
        }
      return !0;
    } finally {
      dt.p = n, et.T = a, Fh(t, e);
    }
  }
  function $h(t, e, l) {
    e = Ze(l, e), e = Ic(t.stateNode, e, 2), t = ia(t, e, 2), t !== null && (fl(t, 2), El(t));
  }
  function Ht(t, e, l) {
    if (t.tag === 3)
      $h(t, t, l);
    else
      for (; e !== null; ) {
        if (e.tag === 3) {
          $h(
            e,
            t,
            l
          );
          break;
        } else if (e.tag === 1) {
          var a = e.stateNode;
          if (typeof e.type.getDerivedStateFromError == "function" || typeof a.componentDidCatch == "function" && (ha === null || !ha.has(a))) {
            t = Ze(l, t), l = kd(2), a = ia(e, l, 2), a !== null && (Id(
              l,
              a,
              e,
              t
            ), fl(a, 2), El(a));
            break;
          }
        }
        e = e.return;
      }
  }
  function Uo(t, e, l) {
    var a = t.pingCache;
    if (a === null) {
      a = t.pingCache = new Ev();
      var n = /* @__PURE__ */ new Set();
      a.set(e, n);
    } else
      n = a.get(e), n === void 0 && (n = /* @__PURE__ */ new Set(), a.set(e, n));
    n.has(l) || (zo = !0, n.add(l), t = Av.bind(null, t, e, l), e.then(t, t));
  }
  function Av(t, e, l) {
    var a = t.pingCache;
    a !== null && a.delete(e), t.pingedLanes |= t.suspendedLanes & l, t.warmLanes &= ~l, Bt === t && (xt & l) === l && ((Zt === 4 || Zt === 3 && (xt & 62914560) === xt && 300 > ve() - us) && (Dt & 2) === 0 ? Dn(t, 0) : is |= l, Nn === xt && (Nn = 0)), El(t);
  }
  function Ph(t, e) {
    e === 0 && (e = Ee()), t = Aa(t, e), t !== null && (fl(t, e), El(t));
  }
  function Cv(t) {
    var e = t.memoizedState, l = 0;
    e !== null && (l = e.retryLane), Ph(t, l);
  }
  function Dv(t, e) {
    var l = 0;
    switch (t.tag) {
      case 31:
      case 13:
        var a = t.stateNode, n = t.memoizedState;
        n !== null && (l = n.retryLane);
        break;
      case 19:
        a = t.stateNode;
        break;
      case 22:
        a = t.stateNode._retryCache;
        break;
      default:
        throw Error(u(314));
    }
    a !== null && a.delete(e), Ph(t, l);
  }
  function Rv(t, e) {
    return Fa(t, e);
  }
  var Un = null, Hn = null, Ho = !1, ms = !1, wo = !1, ga = 0;
  function El(t) {
    t !== Hn && t.next === null && (Hn === null ? Un = Hn = t : Hn = Hn.next = t), ms = !0, Ho || (Ho = !0, Hv());
  }
  function Ui(t, e) {
    if (!wo && ms) {
      wo = !0;
      do
        for (var l = !1, a = Un; a !== null; ) {
          if (t !== 0) {
            var n = a.pendingLanes;
            if (n === 0) var i = 0;
            else {
              var c = a.suspendedLanes, r = a.pingedLanes;
              i = (1 << 31 - Pt(42 | t) + 1) - 1, i &= n & ~(c & ~r), i = i & 201326741 ? i & 201326741 | 1 : i ? i | 2 : 0;
            }
            i !== 0 && (l = !0, am(a, i));
          } else
            i = xt, i = Ta(
              a,
              a === Bt ? i : 0,
              a.cancelPendingCommit !== null || a.timeoutHandle !== -1
            ), (i & 3) === 0 || y(a, i) || (l = !0, am(a, i));
          a = a.next;
        }
      while (l);
      wo = !1;
    }
  }
  function Uv() {
    tm();
  }
  function tm() {
    ms = Ho = !1;
    var t = 0;
    ga !== 0 && Kv() && (t = ga);
    for (var e = ve(), l = null, a = Un; a !== null; ) {
      var n = a.next, i = em(a, e);
      i === 0 ? (a.next = null, l === null ? Un = n : l.next = n, n === null && (Hn = l)) : (l = a, (t !== 0 || (i & 3) !== 0) && (ms = !0)), a = n;
    }
    Qt !== 0 && Qt !== 5 || Ui(t), ga !== 0 && (ga = 0);
  }
  function em(t, e) {
    for (var l = t.suspendedLanes, a = t.pingedLanes, n = t.expirationTimes, i = t.pendingLanes & -62914561; 0 < i; ) {
      var c = 31 - Pt(i), r = 1 << c, v = n[c];
      v === -1 ? ((r & l) === 0 || (r & a) !== 0) && (n[c] = lt(r, e)) : v <= e && (t.expiredLanes |= r), i &= ~r;
    }
    if (e = Bt, l = xt, l = Ta(
      t,
      t === e ? l : 0,
      t.cancelPendingCommit !== null || t.timeoutHandle !== -1
    ), a = t.callbackNode, l === 0 || t === e && (Ut === 2 || Ut === 9) || t.cancelPendingCommit !== null)
      return a !== null && a !== null && ti(a), t.callbackNode = null, t.callbackPriority = 0;
    if ((l & 3) === 0 || y(t, l)) {
      if (e = l & -l, e === t.callbackPriority) return e;
      switch (a !== null && ti(a), Gs(l)) {
        case 2:
        case 8:
          l = au;
          break;
        case 32:
          l = Ea;
          break;
        case 268435456:
          l = nu;
          break;
        default:
          l = Ea;
      }
      return a = lm.bind(null, t), l = Fa(l, a), t.callbackPriority = e, t.callbackNode = l, e;
    }
    return a !== null && a !== null && ti(a), t.callbackPriority = 2, t.callbackNode = null, 2;
  }
  function lm(t, e) {
    if (Qt !== 0 && Qt !== 5)
      return t.callbackNode = null, t.callbackPriority = 0, null;
    var l = t.callbackNode;
    if (hs() && t.callbackNode !== l)
      return null;
    var a = xt;
    return a = Ta(
      t,
      t === Bt ? a : 0,
      t.cancelPendingCommit !== null || t.timeoutHandle !== -1
    ), a === 0 ? null : (Yh(t, a, e), em(t, ve()), t.callbackNode != null && t.callbackNode === l ? lm.bind(null, t) : null);
  }
  function am(t, e) {
    if (hs()) return null;
    Yh(t, e, !0);
  }
  function Hv() {
    kv(function() {
      (Dt & 6) !== 0 ? Fa(
        lu,
        Uv
      ) : tm();
    });
  }
  function qo() {
    if (ga === 0) {
      var t = wa;
      t === 0 && (t = kl, kl <<= 1, (kl & 261888) === 0 && (kl = 256)), ga = t;
    }
    return ga;
  }
  function nm(t) {
    return t == null || typeof t == "symbol" || typeof t == "boolean" ? null : typeof t == "function" ? t : ru(t);
  }
  function wv(t, e, l, a, n) {
    if (e === "submit" && l && l.stateNode === n) {
      var i = nm(
        (n[xe] || null).action
      ), c = a.submitter;
      c && (e = (e = c[xe] || null) ? nm(e.formAction) : c.getAttribute("formAction"), e !== null && (i = e, c = null));
      var r = new mu(
        "action",
        "action",
        null,
        a,
        n
      );
      t.push({
        event: r,
        listeners: [
          {
            instance: null,
            listener: function() {
              if (a.defaultPrevented) {
                if (ga !== 0) {
                  var v = new FormData(n, c);
                  Xc(
                    l,
                    {
                      pending: !0,
                      data: v,
                      method: n.method,
                      action: i
                    },
                    null,
                    v
                  );
                }
              } else
                typeof i == "function" && (r.preventDefault(), v = new FormData(n, c), Xc(
                  l,
                  {
                    pending: !0,
                    data: v,
                    method: n.method,
                    action: i
                  },
                  i,
                  v
                ));
            },
            currentTarget: n
          }
        ]
      });
    }
  }
  for (var Bo = 0; Bo < cc.length; Bo++) {
    var Lo = cc[Bo], qv = Lo.toLowerCase(), Bv = Lo[0].toUpperCase() + Lo.slice(1);
    al(
      qv,
      "on" + Bv
    );
  }
  al(Af, "onAnimationEnd"), al(Cf, "onAnimationIteration"), al(Df, "onAnimationStart"), al("dblclick", "onDoubleClick"), al("focusin", "onFocus"), al("focusout", "onBlur"), al(J0, "onTransitionRun"), al(k0, "onTransitionStart"), al(I0, "onTransitionCancel"), al(Rf, "onTransitionEnd"), ln("onMouseEnter", ["mouseout", "mouseover"]), ln("onMouseLeave", ["mouseout", "mouseover"]), ln("onPointerEnter", ["pointerout", "pointerover"]), ln("onPointerLeave", ["pointerout", "pointerover"]), Na(
    "onChange",
    "change click focusin focusout input keydown keyup selectionchange".split(" ")
  ), Na(
    "onSelect",
    "focusout contextmenu dragend focusin keydown keyup mousedown mouseup selectionchange".split(
      " "
    )
  ), Na("onBeforeInput", [
    "compositionend",
    "keypress",
    "textInput",
    "paste"
  ]), Na(
    "onCompositionEnd",
    "compositionend focusout keydown keypress keyup mousedown".split(" ")
  ), Na(
    "onCompositionStart",
    "compositionstart focusout keydown keypress keyup mousedown".split(" ")
  ), Na(
    "onCompositionUpdate",
    "compositionupdate focusout keydown keypress keyup mousedown".split(" ")
  );
  var Hi = "abort canplay canplaythrough durationchange emptied encrypted ended error loadeddata loadedmetadata loadstart pause play playing progress ratechange resize seeked seeking stalled suspend timeupdate volumechange waiting".split(
    " "
  ), Lv = new Set(
    "beforetoggle cancel close invalid load scroll scrollend toggle".split(" ").concat(Hi)
  );
  function im(t, e) {
    e = (e & 4) !== 0;
    for (var l = 0; l < t.length; l++) {
      var a = t[l], n = a.event;
      a = a.listeners;
      t: {
        var i = void 0;
        if (e)
          for (var c = a.length - 1; 0 <= c; c--) {
            var r = a[c], v = r.instance, z = r.currentTarget;
            if (r = r.listener, v !== i && n.isPropagationStopped())
              break t;
            i = r, n.currentTarget = z;
            try {
              i(n);
            } catch (C) {
              yu(C);
            }
            n.currentTarget = null, i = v;
          }
        else
          for (c = 0; c < a.length; c++) {
            if (r = a[c], v = r.instance, z = r.currentTarget, r = r.listener, v !== i && n.isPropagationStopped())
              break t;
            i = r, n.currentTarget = z;
            try {
              i(n);
            } catch (C) {
              yu(C);
            }
            n.currentTarget = null, i = v;
          }
      }
    }
  }
  function Et(t, e) {
    var l = e[Qr];
    l === void 0 && (l = e[Qr] = /* @__PURE__ */ new Set());
    var a = t + "__bubble";
    l.has(a) || (um(e, t, 2, !1), l.add(a));
  }
  function Go(t, e, l) {
    var a = 0;
    e && (a |= 4), um(
      l,
      t,
      a,
      e
    );
  }
  var gs = "_reactListening" + Math.random().toString(36).slice(2);
  function Yo(t) {
    if (!t[gs]) {
      t[gs] = !0, Kr.forEach(function(l) {
        l !== "selectionchange" && (Lv.has(l) || Go(l, !1, t), Go(l, !0, t));
      });
      var e = t.nodeType === 9 ? t : t.ownerDocument;
      e === null || e[gs] || (e[gs] = !0, Go("selectionchange", !1, e));
    }
  }
  function um(t, e, l, a) {
    switch (Im(e)) {
      case 2:
        var n = Cy;
        break;
      case 8:
        n = Dy;
        break;
      default:
        n = sr;
    }
    l = n.bind(
      null,
      e,
      l,
      t
    ), n = void 0, !ks || e !== "touchstart" && e !== "touchmove" && e !== "wheel" || (n = !0), a ? n !== void 0 ? t.addEventListener(e, l, {
      capture: !0,
      passive: n
    }) : t.addEventListener(e, l, !0) : n !== void 0 ? t.addEventListener(e, l, {
      passive: n
    }) : t.addEventListener(e, l, !1);
  }
  function Vo(t, e, l, a, n) {
    var i = a;
    if ((e & 1) === 0 && (e & 2) === 0 && a !== null)
      t: for (; ; ) {
        if (a === null) return;
        var c = a.tag;
        if (c === 3 || c === 4) {
          var r = a.stateNode.containerInfo;
          if (r === n) break;
          if (c === 4)
            for (c = a.return; c !== null; ) {
              var v = c.tag;
              if ((v === 3 || v === 4) && c.stateNode.containerInfo === n)
                return;
              c = c.return;
            }
          for (; r !== null; ) {
            if (c = Oa(r), c === null) return;
            if (v = c.tag, v === 5 || v === 6 || v === 26 || v === 27) {
              a = i = c;
              continue t;
            }
            r = r.parentNode;
          }
        }
        a = a.return;
      }
    uf(function() {
      var z = i, C = Ks(l), w = [];
      t: {
        var E = Uf.get(t);
        if (E !== void 0) {
          var M = mu, k = t;
          switch (t) {
            case "keypress":
              if (du(l) === 0) break t;
            case "keydown":
            case "keyup":
              M = x0;
              break;
            case "focusin":
              k = "focus", M = $s;
              break;
            case "focusout":
              k = "blur", M = $s;
              break;
            case "beforeblur":
            case "afterblur":
              M = $s;
              break;
            case "click":
              if (l.button === 2) break t;
            case "auxclick":
            case "dblclick":
            case "mousedown":
            case "mousemove":
            case "mouseup":
            case "mouseout":
            case "mouseover":
            case "contextmenu":
              M = of;
              break;
            case "drag":
            case "dragend":
            case "dragenter":
            case "dragexit":
            case "dragleave":
            case "dragover":
            case "dragstart":
            case "drop":
              M = f0;
              break;
            case "touchcancel":
            case "touchend":
            case "touchmove":
            case "touchstart":
              M = j0;
              break;
            case Af:
            case Cf:
            case Df:
              M = m0;
              break;
            case Rf:
              M = A0;
              break;
            case "scroll":
            case "scrollend":
              M = o0;
              break;
            case "wheel":
              M = D0;
              break;
            case "copy":
            case "cut":
            case "paste":
              M = v0;
              break;
            case "gotpointercapture":
            case "lostpointercapture":
            case "pointercancel":
            case "pointerdown":
            case "pointermove":
            case "pointerout":
            case "pointerover":
            case "pointerup":
              M = ff;
              break;
            case "submit":
              M = O0;
              break;
            case "toggle":
            case "beforetoggle":
              M = U0;
          }
          var tt = (e & 4) !== 0, vt = !tt && (t === "scroll" || t === "scrollend"), x = tt ? E !== null ? E + "Capture" : null : E;
          tt = [];
          for (var b = z, O; b !== null; ) {
            var H = b;
            if (O = H.stateNode, H = H.tag, H !== 5 && H !== 26 && H !== 27 || O === null || x === null || (H = ai(b, x), H != null && tt.push(
              wi(b, H, O)
            )), vt) break;
            b = b.return;
          }
          0 < tt.length && (E = new M(
            E,
            k,
            null,
            l,
            C
          ), w.push({ event: E, listeners: tt }));
        }
      }
      if ((e & 7) === 0) {
        t: {
          if (M = t === "mouseover" || t === "pointerover", E = t === "mouseout" || t === "pointerout", M && l !== Zs && (k = l.relatedTarget || l.fromElement) && (Oa(k) || k[Pa]))
            break t;
          (E || M) && (k = C.window === C ? C : (M = C.ownerDocument) ? M.defaultView || M.parentWindow : window, E ? (M = l.relatedTarget || l.toElement, E = z, M = M ? Oa(M) : null, M !== null && (vt = m(M), tt = M.tag, M !== vt || tt !== 5 && tt !== 27 && tt !== 6) && (M = null)) : (E = null, M = z), E !== M && (tt = of, H = "onMouseLeave", x = "onMouseEnter", b = "mouse", (t === "pointerout" || t === "pointerover") && (tt = ff, H = "onPointerLeave", x = "onPointerEnter", b = "pointer"), vt = E == null ? k : li(E), O = M == null ? k : li(M), k = new tt(
            H,
            b + "leave",
            E,
            l,
            C
          ), k.target = vt, k.relatedTarget = O, H = null, Oa(C) === z && (tt = new tt(
            x,
            b + "enter",
            M,
            l,
            C
          ), tt.target = O, tt.relatedTarget = vt, H = tt), vt = H, tt = E && M ? it(
            E,
            M,
            Gv
          ) : null, E !== null && sm(
            w,
            k,
            E,
            tt,
            !1
          ), M !== null && vt !== null && sm(
            w,
            vt,
            M,
            tt,
            !0
          )));
        }
        t: {
          if (E = z ? li(z) : window, M = E.nodeName && E.nodeName.toLowerCase(), M === "select" || M === "input" && E.type === "file")
            var W = Sf;
          else if (yf(E))
            if (bf)
              W = X0;
            else {
              W = V0;
              var zt = Y0;
            }
          else
            M = E.nodeName, !M || M.toLowerCase() !== "input" || E.type !== "checkbox" && E.type !== "radio" ? z && Xs(z.elementType) && (W = Sf) : W = Q0;
          if (W && (W = W(t, z))) {
            pf(
              w,
              W,
              l,
              C
            );
            break t;
          }
          zt && zt(t, E, z);
        }
        switch (zt = z ? li(z) : window, t) {
          case "focusin":
            (yf(zt) || zt.contentEditable === "true") && (on = zt, ic = z, fi = null);
            break;
          case "focusout":
            fi = ic = on = null;
            break;
          case "mousedown":
            uc = !0;
            break;
          case "contextmenu":
          case "mouseup":
          case "dragend":
            uc = !1, jf(w, l, C);
            break;
          case "selectionchange":
            if (K0) break;
          case "keydown":
          case "keyup":
            jf(w, l, C);
        }
        var st;
        if (tc)
          t: {
            switch (t) {
              case "compositionstart":
                var ot = "onCompositionStart";
                break t;
              case "compositionend":
                ot = "onCompositionEnd";
                break t;
              case "compositionupdate":
                ot = "onCompositionUpdate";
                break t;
            }
            ot = void 0;
          }
        else
          cn ? gf(t, l) && (ot = "onCompositionEnd") : t === "keydown" && l.keyCode === 229 && (ot = "onCompositionStart");
        ot && (df && l.locale !== "ko" && (cn || ot !== "onCompositionStart" ? ot === "onCompositionEnd" && cn && (st = sf()) : (Wl = C, Is = "value" in Wl ? Wl.value : Wl.textContent, cn = !0)), zt = vs(z, ot), 0 < zt.length && (ot = new rf(
          ot,
          t,
          null,
          l,
          C
        ), w.push({ event: ot, listeners: zt }), st ? ot.data = st : (st = vf(l), st !== null && (ot.data = st)))), (st = w0 ? q0(t, l) : B0(t, l)) && (ot = vs(z, "onBeforeInput"), 0 < ot.length && (zt = new rf(
          "onBeforeInput",
          "beforeinput",
          null,
          l,
          C
        ), w.push({
          event: zt,
          listeners: ot
        }), zt.data = st)), wv(
          w,
          t,
          z,
          l,
          C
        );
      }
      im(w, e);
    });
  }
  function wi(t, e, l) {
    return {
      instance: t,
      listener: e,
      currentTarget: l
    };
  }
  function vs(t, e) {
    for (var l = e + "Capture", a = []; t !== null; ) {
      var n = t, i = n.stateNode;
      if (n = n.tag, n !== 5 && n !== 26 && n !== 27 || i === null || (n = ai(t, l), n != null && a.unshift(
        wi(t, n, i)
      ), n = ai(t, e), n != null && a.push(
        wi(t, n, i)
      )), t.tag === 3) return a;
      t = t.return;
    }
    return [];
  }
  function Gv(t) {
    if (t === null) return null;
    do
      t = t.return;
    while (t && t.tag !== 5 && t.tag !== 27);
    return t || null;
  }
  function sm(t, e, l, a, n) {
    for (var i = e._reactName, c = []; l !== null && l !== a; ) {
      var r = l, v = r.alternate, z = r.stateNode;
      if (r = r.tag, v !== null && v === a) break;
      r !== 5 && r !== 26 && r !== 27 || z === null || (v = z, n ? (z = ai(l, i), z != null && c.unshift(
        wi(l, z, v)
      )) : n || (z = ai(l, i), z != null && c.push(
        wi(l, z, v)
      ))), l = l.return;
    }
    c.length !== 0 && t.push({ event: e, listeners: c });
  }
  var Yv = /\r\n?/g, Vv = /\u0000|\uFFFD/g;
  function cm(t) {
    return (typeof t == "string" ? t : "" + t).replace(Yv, `
`).replace(Vv, "");
  }
  function om(t, e) {
    return e = cm(e), cm(t) === e;
  }
  function wt(t, e, l, a, n, i) {
    switch (l) {
      case "children":
        if (typeof a == "string")
          e === "body" || e === "textarea" && a === "" || nn(t, a);
        else if (typeof a == "number" || typeof a == "bigint")
          e !== "body" && nn(t, "" + a);
        else return;
        break;
      case "className":
        ou(t, "class", a);
        break;
      case "tabIndex":
        ou(t, "tabindex", a);
        break;
      case "dir":
      case "role":
      case "viewBox":
      case "width":
      case "height":
        ou(t, l, a);
        break;
      case "style":
        af(t, a, i);
        return;
      case "data":
        if (e !== "object") {
          ou(t, "data", a);
          break;
        }
      case "src":
      case "href":
        if (a === "" && (e !== "a" || l !== "href")) {
          t.removeAttribute(l);
          break;
        }
        if (a == null || typeof a == "function" || typeof a == "symbol" || typeof a == "boolean") {
          t.removeAttribute(l);
          break;
        }
        a = ru(a), t.setAttribute(l, a);
        break;
      case "action":
      case "formAction":
        if (typeof a == "function") {
          t.setAttribute(
            l,
            "javascript:throw new Error('A React form was unexpectedly submitted. If you called form.submit() manually, consider using form.requestSubmit() instead. If you\\'re trying to use event.stopPropagation() in a submit event handler, consider also calling event.preventDefault().')"
          );
          break;
        } else
          typeof i == "function" && (l === "formAction" ? (e !== "input" && wt(t, e, "name", n.name, n, null), wt(
            t,
            e,
            "formEncType",
            n.formEncType,
            n,
            null
          ), wt(
            t,
            e,
            "formMethod",
            n.formMethod,
            n,
            null
          ), wt(
            t,
            e,
            "formTarget",
            n.formTarget,
            n,
            null
          )) : (wt(t, e, "encType", n.encType, n, null), wt(t, e, "method", n.method, n, null), wt(t, e, "target", n.target, n, null)));
        if (a == null || typeof a == "symbol" || typeof a == "boolean") {
          t.removeAttribute(l);
          break;
        }
        a = ru(a), t.setAttribute(l, a);
        break;
      case "onClick":
        a != null && (t.onclick = dl);
        return;
      case "onScroll":
        a != null && Et("scroll", t);
        return;
      case "onScrollEnd":
        a != null && Et("scrollend", t);
        return;
      case "dangerouslySetInnerHTML":
        if (a != null) {
          if (typeof a != "object" || !("__html" in a))
            throw Error(u(61));
          if (l = a.__html, l != null) {
            if (n.children != null) throw Error(u(60));
            (i != null ? i.__html : void 0) !== l && (t.innerHTML = l);
          }
        }
        break;
      case "multiple":
        t.multiple = a && typeof a != "function" && typeof a != "symbol";
        break;
      case "muted":
        t.muted = a && typeof a != "function" && typeof a != "symbol";
        break;
      case "suppressContentEditableWarning":
      case "suppressHydrationWarning":
      case "defaultValue":
      case "defaultChecked":
      case "innerHTML":
      case "ref":
        break;
      case "autoFocus":
        break;
      case "xlinkHref":
        if (a == null || typeof a == "function" || typeof a == "boolean" || typeof a == "symbol") {
          t.removeAttribute("xlink:href");
          break;
        }
        l = ru(a), t.setAttributeNS(
          "http://www.w3.org/1999/xlink",
          "xlink:href",
          l
        );
        break;
      case "contentEditable":
      case "spellCheck":
      case "draggable":
      case "value":
      case "autoReverse":
      case "externalResourcesRequired":
      case "focusable":
      case "preserveAlpha":
        a != null && typeof a != "function" && typeof a != "symbol" ? t.setAttribute(l, a) : t.removeAttribute(l);
        break;
      case "inert":
      case "allowFullScreen":
      case "async":
      case "autoPlay":
      case "controls":
      case "credentialless":
      case "default":
      case "defer":
      case "disabled":
      case "disablePictureInPicture":
      case "disableRemotePlayback":
      case "formNoValidate":
      case "hidden":
      case "loop":
      case "noModule":
      case "noValidate":
      case "open":
      case "playsInline":
      case "readOnly":
      case "required":
      case "reversed":
      case "scoped":
      case "seamless":
      case "itemScope":
        a && typeof a != "function" && typeof a != "symbol" ? t.setAttribute(l, "") : t.removeAttribute(l);
        break;
      case "capture":
      case "download":
        a === !0 ? t.setAttribute(l, "") : a !== !1 && a != null && typeof a != "function" && typeof a != "symbol" ? t.setAttribute(l, a) : t.removeAttribute(l);
        break;
      case "cols":
      case "rows":
      case "size":
      case "span":
        a != null && typeof a != "function" && typeof a != "symbol" && !isNaN(a) && 1 <= a ? t.setAttribute(l, a) : t.removeAttribute(l);
        break;
      case "rowSpan":
      case "start":
        a == null || typeof a == "function" || typeof a == "symbol" || isNaN(a) ? t.removeAttribute(l) : t.setAttribute(l, a);
        break;
      case "popover":
        Et("beforetoggle", t), Et("toggle", t), cu(t, "popover", a);
        break;
      case "xlinkActuate":
        Al(
          t,
          "http://www.w3.org/1999/xlink",
          "xlink:actuate",
          a
        );
        break;
      case "xlinkArcrole":
        Al(
          t,
          "http://www.w3.org/1999/xlink",
          "xlink:arcrole",
          a
        );
        break;
      case "xlinkRole":
        Al(
          t,
          "http://www.w3.org/1999/xlink",
          "xlink:role",
          a
        );
        break;
      case "xlinkShow":
        Al(
          t,
          "http://www.w3.org/1999/xlink",
          "xlink:show",
          a
        );
        break;
      case "xlinkTitle":
        Al(
          t,
          "http://www.w3.org/1999/xlink",
          "xlink:title",
          a
        );
        break;
      case "xlinkType":
        Al(
          t,
          "http://www.w3.org/1999/xlink",
          "xlink:type",
          a
        );
        break;
      case "xmlBase":
        Al(
          t,
          "http://www.w3.org/XML/1998/namespace",
          "xml:base",
          a
        );
        break;
      case "xmlLang":
        Al(
          t,
          "http://www.w3.org/XML/1998/namespace",
          "xml:lang",
          a
        );
        break;
      case "xmlSpace":
        Al(
          t,
          "http://www.w3.org/XML/1998/namespace",
          "xml:space",
          a
        );
        break;
      case "is":
        cu(t, "is", a);
        break;
      case "innerText":
      case "textContent":
        return;
      default:
        if (!(2 < l.length) || l[0] !== "o" && l[0] !== "O" || l[1] !== "n" && l[1] !== "N")
          l = s0.get(l) || l, cu(t, l, a);
        else return;
    }
    At = !0;
  }
  function Qo(t, e, l, a, n, i) {
    switch (l) {
      case "style":
        af(t, a, i);
        return;
      case "dangerouslySetInnerHTML":
        if (a != null) {
          if (typeof a != "object" || !("__html" in a))
            throw Error(u(61));
          if (l = a.__html, l != null) {
            if (n.children != null) throw Error(u(60));
            (i != null ? i.__html : void 0) !== l && (t.innerHTML = l);
          }
        }
        break;
      case "children":
        if (typeof a == "string") nn(t, a);
        else if (typeof a == "number" || typeof a == "bigint")
          nn(t, "" + a);
        else return;
        break;
      case "onScroll":
        a != null && Et("scroll", t);
        return;
      case "onScrollEnd":
        a != null && Et("scrollend", t);
        return;
      case "onClick":
        a != null && (t.onclick = dl);
        return;
      case "suppressContentEditableWarning":
      case "suppressHydrationWarning":
      case "innerHTML":
      case "ref":
        return;
      case "innerText":
      case "textContent":
        return;
      default:
        if (!Jr.hasOwnProperty(l))
          t: {
            if (l[0] === "o" && l[1] === "n" && (n = l.endsWith("Capture"), i = l.slice(2, n ? l.length - 7 : void 0), e = t[xe] || null, e = e != null ? e[l] : null, typeof e == "function" && t.removeEventListener(i, e, n), typeof a == "function")) {
              typeof e != "function" && e !== null && (l in t ? t[l] = null : t.hasAttribute(l) && t.removeAttribute(l)), t.addEventListener(i, a, n);
              break t;
            }
            At = !0, l in t ? t[l] = a : a === !0 ? t.setAttribute(l, "") : cu(t, l, a);
          }
        return;
    }
    At = !0;
  }
  function he(t, e, l) {
    switch (e) {
      case "div":
      case "span":
      case "svg":
      case "path":
      case "a":
      case "g":
      case "p":
      case "li":
        break;
      case "img":
        Et("error", t), Et("load", t);
        var a = !1, n = !1, i;
        for (i in l)
          if (l.hasOwnProperty(i)) {
            var c = l[i];
            if (c != null)
              switch (i) {
                case "src":
                  a = !0;
                  break;
                case "srcSet":
                  n = !0;
                  break;
                case "children":
                case "dangerouslySetInnerHTML":
                  throw Error(u(137, e));
                default:
                  wt(t, e, i, c, l, null);
              }
          }
        n && wt(t, e, "srcSet", l.srcSet, l, null), a && wt(t, e, "src", l.src, l, null);
        return;
      case "input":
        Et("invalid", t);
        var r = i = c = n = null, v = null, z = null;
        for (a in l)
          if (l.hasOwnProperty(a)) {
            var C = l[a];
            if (C != null)
              switch (a) {
                case "name":
                  n = C;
                  break;
                case "type":
                  c = C;
                  break;
                case "checked":
                  v = C;
                  break;
                case "defaultChecked":
                  z = C;
                  break;
                case "value":
                  i = C;
                  break;
                case "defaultValue":
                  r = C;
                  break;
                case "children":
                case "dangerouslySetInnerHTML":
                  if (C != null)
                    throw Error(u(137, e));
                  break;
                default:
                  wt(t, e, a, C, l, null);
              }
          }
        Pr(
          t,
          i,
          r,
          v,
          z,
          c,
          n,
          !1
        );
        return;
      case "select":
        Et("invalid", t), a = c = i = null;
        for (n in l)
          if (l.hasOwnProperty(n) && (r = l[n], r != null))
            switch (n) {
              case "value":
                i = r;
                break;
              case "defaultValue":
                c = r;
                break;
              case "multiple":
                a = r;
              default:
                wt(t, e, n, r, l, null);
            }
        e = i, l = c, t.multiple = !!a, e != null ? an(t, !!a, e, !1) : l != null && an(t, !!a, l, !0);
        return;
      case "textarea":
        Et("invalid", t), i = n = a = null;
        for (c in l)
          if (l.hasOwnProperty(c) && (r = l[c], r != null))
            switch (c) {
              case "value":
                a = r;
                break;
              case "defaultValue":
                n = r;
                break;
              case "children":
                i = r;
                break;
              case "dangerouslySetInnerHTML":
                if (r != null) throw Error(u(91));
                break;
              default:
                wt(t, e, c, r, l, null);
            }
        ef(t, a, n, i);
        return;
      case "option":
        for (v in l)
          if (l.hasOwnProperty(v) && (a = l[v], a != null))
            switch (v) {
              case "selected":
                t.selected = a && typeof a != "function" && typeof a != "symbol";
                break;
              default:
                wt(t, e, v, a, l, null);
            }
        return;
      case "dialog":
        Et("beforetoggle", t), Et("toggle", t), Et("cancel", t), Et("close", t);
        break;
      case "iframe":
      case "object":
        Et("load", t);
        break;
      case "video":
      case "audio":
        for (a = 0; a < Hi.length; a++)
          Et(Hi[a], t);
        break;
      case "image":
        Et("error", t), Et("load", t);
        break;
      case "details":
        Et("toggle", t);
        break;
      case "embed":
      case "source":
      case "link":
        Et("error", t), Et("load", t);
      case "area":
      case "base":
      case "br":
      case "col":
      case "hr":
      case "keygen":
      case "meta":
      case "param":
      case "track":
      case "wbr":
      case "menuitem":
        for (z in l)
          if (l.hasOwnProperty(z) && (a = l[z], a != null))
            switch (z) {
              case "children":
              case "dangerouslySetInnerHTML":
                throw Error(u(137, e));
              default:
                wt(t, e, z, a, l, null);
            }
        return;
      default:
        if (Xs(e)) {
          for (C in l)
            l.hasOwnProperty(C) && (a = l[C], a !== void 0 && Qo(
              t,
              e,
              C,
              a,
              l,
              void 0
            ));
          return;
        }
    }
    for (r in l)
      l.hasOwnProperty(r) && (a = l[r], a != null && wt(t, e, r, a, l, null));
  }
  var Qv = {};
  function Xv(t, e, l, a) {
    switch (e) {
      case "div":
      case "span":
      case "svg":
      case "path":
      case "a":
      case "g":
      case "p":
      case "li":
        break;
      case "input":
        var n = null, i = null, c = null, r = null, v = null, z = null, C = null;
        for (M in l) {
          var w = l[M];
          if (l.hasOwnProperty(M) && w != null)
            switch (M) {
              case "checked":
                break;
              case "value":
                break;
              case "defaultValue":
                v = w;
              default:
                a.hasOwnProperty(M) || wt(t, e, M, null, a, w);
            }
        }
        for (var E in a) {
          var M = a[E];
          if (w = l[E], a.hasOwnProperty(E) && (M != null || w != null))
            switch (E) {
              case "type":
                M !== w && (At = !0), i = M;
                break;
              case "name":
                M !== w && (At = !0), n = M;
                break;
              case "checked":
                M !== w && (At = !0), z = M;
                break;
              case "defaultChecked":
                M !== w && (At = !0), C = M;
                break;
              case "value":
                M !== w && (At = !0), c = M;
                break;
              case "defaultValue":
                M !== w && (At = !0), r = M;
                break;
              case "children":
              case "dangerouslySetInnerHTML":
                if (M != null)
                  throw Error(u(137, e));
                break;
              default:
                M !== w && wt(
                  t,
                  e,
                  E,
                  M,
                  a,
                  w
                );
            }
        }
        Vs(
          t,
          c,
          r,
          v,
          z,
          C,
          i,
          n
        );
        return;
      case "select":
        M = c = r = E = null;
        for (i in l)
          if (v = l[i], l.hasOwnProperty(i) && v != null)
            switch (i) {
              case "value":
                break;
              case "multiple":
                M = v;
              default:
                a.hasOwnProperty(i) || wt(
                  t,
                  e,
                  i,
                  null,
                  a,
                  v
                );
            }
        for (n in a)
          if (i = a[n], v = l[n], a.hasOwnProperty(n) && (i != null || v != null))
            switch (n) {
              case "value":
                i !== v && (At = !0), E = i;
                break;
              case "defaultValue":
                i !== v && (At = !0), r = i;
                break;
              case "multiple":
                i !== v && (At = !0), c = i;
              default:
                i !== v && wt(
                  t,
                  e,
                  n,
                  i,
                  a,
                  v
                );
            }
        e = r, l = c, a = M, E != null ? an(t, !!l, E, !1) : !!a != !!l && (e != null ? an(t, !!l, e, !0) : an(t, !!l, l ? [] : "", !1));
        return;
      case "textarea":
        M = E = null;
        for (r in l)
          if (n = l[r], l.hasOwnProperty(r) && n != null && !a.hasOwnProperty(r))
            switch (r) {
              case "value":
                break;
              case "children":
                break;
              default:
                wt(t, e, r, null, a, n);
            }
        for (c in a)
          if (n = a[c], i = l[c], a.hasOwnProperty(c) && (n != null || i != null))
            switch (c) {
              case "value":
                n !== i && (At = !0), E = n;
                break;
              case "defaultValue":
                n !== i && (At = !0), M = n;
                break;
              case "children":
                break;
              case "dangerouslySetInnerHTML":
                if (n != null) throw Error(u(91));
                break;
              default:
                n !== i && wt(t, e, c, n, a, i);
            }
        tf(t, E, M);
        return;
      case "option":
        for (var k in l)
          if (E = l[k], l.hasOwnProperty(k) && E != null && !a.hasOwnProperty(k))
            switch (k) {
              case "selected":
                t.selected = !1;
                break;
              default:
                wt(
                  t,
                  e,
                  k,
                  null,
                  a,
                  E
                );
            }
        for (v in a)
          if (E = a[v], M = l[v], a.hasOwnProperty(v) && E !== M && (E != null || M != null))
            switch (v) {
              case "selected":
                E !== M && (At = !0), t.selected = E && typeof E != "function" && typeof E != "symbol";
                break;
              default:
                wt(
                  t,
                  e,
                  v,
                  E,
                  a,
                  M
                );
            }
        return;
      case "img":
      case "link":
      case "area":
      case "base":
      case "br":
      case "col":
      case "embed":
      case "hr":
      case "keygen":
      case "meta":
      case "param":
      case "source":
      case "track":
      case "wbr":
      case "menuitem":
        for (var tt in l)
          E = l[tt], l.hasOwnProperty(tt) && E != null && !a.hasOwnProperty(tt) && wt(t, e, tt, null, a, E);
        for (z in a)
          if (E = a[z], M = l[z], a.hasOwnProperty(z) && E !== M && (E != null || M != null))
            switch (z) {
              case "children":
              case "dangerouslySetInnerHTML":
                if (E != null)
                  throw Error(u(137, e));
                break;
              default:
                wt(
                  t,
                  e,
                  z,
                  E,
                  a,
                  M
                );
            }
        return;
      default:
        if (Xs(e)) {
          for (var vt in l)
            E = l[vt], l.hasOwnProperty(vt) && E !== void 0 && !a.hasOwnProperty(vt) && Qo(
              t,
              e,
              vt,
              void 0,
              a,
              E
            );
          for (C in a)
            E = a[C], M = l[C], !a.hasOwnProperty(C) || E === M || E === void 0 && M === void 0 || Qo(
              t,
              e,
              C,
              E,
              a,
              M
            );
          return;
        }
    }
    for (var x in l)
      E = l[x], l.hasOwnProperty(x) && E != null && !a.hasOwnProperty(x) && wt(t, e, x, null, a, E);
    for (w in a)
      E = a[w], M = l[w], !a.hasOwnProperty(w) || E === M || E == null && M == null || wt(t, e, w, E, a, M);
  }
  function rm(t) {
    switch (t) {
      case "css":
      case "script":
      case "font":
      case "img":
      case "image":
      case "input":
      case "link":
        return !0;
      default:
        return !1;
    }
  }
  function Zv() {
    if (typeof performance.getEntriesByType == "function") {
      for (var t = 0, e = 0, l = performance.getEntriesByType("resource"), a = 0; a < l.length; a++) {
        var n = l[a], i = n.transferSize, c = n.initiatorType, r = n.duration;
        if (i && r && rm(c)) {
          for (c = 0, r = n.responseEnd, a += 1; a < l.length; a++) {
            var v = l[a], z = v.startTime;
            if (z > r) break;
            var C = v.transferSize, w = v.initiatorType;
            C && rm(w) && (v = v.responseEnd, c += C * (v < r ? 1 : (r - z) / (v - z)));
          }
          if (--a, e += 8 * (i + c) / (n.duration / 1e3), t++, 10 < t) break;
        }
      }
      if (0 < t) return e / t / 1e6;
    }
    return navigator.connection && (t = navigator.connection.downlink, typeof t == "number") ? t : 5;
  }
  var Xo = null, Zo = null;
  function qi(t) {
    return t.nodeType === 9 ? t : t.ownerDocument;
  }
  function fm(t) {
    switch (t) {
      case "http://www.w3.org/2000/svg":
        return 1;
      case "http://www.w3.org/1998/Math/MathML":
        return 2;
      default:
        return 0;
    }
  }
  function dm(t, e) {
    if (t === 0)
      switch (e) {
        case "svg":
          return 1;
        case "math":
          return 2;
        default:
          return 0;
      }
    return t === 1 && e === "foreignObject" ? 0 : t;
  }
  function hm(t, e, l, a) {
    return l = qi(
      l
    ).createElement(t), l[ce] = a, l[xe] = e, he(l, t, e), le(l), l;
  }
  function Ko(t, e) {
    return t === "textarea" || t === "noscript" || typeof e.children == "string" || typeof e.children == "number" || typeof e.children == "bigint" || typeof e.dangerouslySetInnerHTML == "object" && e.dangerouslySetInnerHTML !== null && e.dangerouslySetInnerHTML.__html != null;
  }
  var Jo = null;
  function Kv() {
    var t = window.event;
    return t && t.type === "popstate" ? t === Jo ? !1 : (Jo = t, !0) : (Jo = null, !1);
  }
  var ko = typeof setTimeout == "function" ? setTimeout : void 0, Jv = typeof clearTimeout == "function" ? clearTimeout : void 0, mm = typeof Promise == "function" ? Promise : void 0, gm = typeof requestAnimationFrame == "function" ? requestAnimationFrame : ko, kv = typeof queueMicrotask == "function" ? queueMicrotask : typeof mm < "u" ? function(t) {
    return mm.resolve(null).then(t).catch(Iv);
  } : ko;
  function Iv(t) {
    setTimeout(function() {
      throw t;
    });
  }
  function va(t) {
    return t === "head";
  }
  function vm(t, e) {
    var l = e, a = 0;
    do {
      var n = l.nextSibling;
      if (t.removeChild(l), n && n.nodeType === 8)
        if (l = n.data, l === "/$" || l === "/&") {
          if (a === 0) {
            t.removeChild(n), Vn(e);
            return;
          }
          a--;
        } else if (l === "$" || l === "$?" || l === "$~" || l === "$!" || l === "&")
          a++;
        else if (l === "html")
          lr(
            t.ownerDocument.documentElement
          );
        else if (l === "head") {
          l = t.ownerDocument.head, lr(l);
          for (var i = l.firstChild; i; ) {
            var c = i.nextSibling, r = i.nodeName;
            i[ei] || r === "SCRIPT" || r === "STYLE" || r === "LINK" && i.rel.toLowerCase() === "stylesheet" || l.removeChild(i), i = c;
          }
        } else
          l === "body" && lr(t.ownerDocument.body);
      l = n;
    } while (l);
    Vn(e);
  }
  function ym(t, e) {
    var l = t;
    t = 0;
    do {
      var a = l.nextSibling;
      if (l.nodeType === 1 ? e ? (l._stashedDisplay = l.style.display, l.style.display = "none") : (l.style.display = l._stashedDisplay || "", l.getAttribute("style") === "" && l.removeAttribute("style")) : l.nodeType === 3 && (e ? (l._stashedText = l.nodeValue, l.nodeValue = "") : l.nodeValue = l._stashedText || ""), a && a.nodeType === 8)
        if (l = a.data, l === "/$") {
          if (t === 0) break;
          t--;
        } else
          l !== "$" && l !== "$?" && l !== "$~" && l !== "$!" || t++;
      l = a;
    } while (l);
  }
  function pm(t, e, l) {
    if (e = CSS.escape(e) !== e ? "r-" + btoa(e).replace(/=/g, "") : e, t.style.viewTransitionName = e, l != null && (t.style.viewTransitionClass = l), l = getComputedStyle(t), l.display === "inline") {
      if (e = t.getClientRects(), e.length === 1) var a = 1;
      else
        for (var n = a = 0; n < e.length; n++) {
          var i = e[n];
          0 < i.width && 0 < i.height && a++;
        }
      a === 1 && (t = t.style, t.display = e.length === 1 ? "inline-block" : "block", t.marginTop = "-" + l.paddingTop, t.marginBottom = "-" + l.paddingBottom);
    }
  }
  function Sm(t, e) {
    t = t.style, e = e.style;
    var l = e != null ? e.hasOwnProperty("viewTransitionName") ? e.viewTransitionName : e.hasOwnProperty("view-transition-name") ? e["view-transition-name"] : null : null;
    t.viewTransitionName = l == null || typeof l == "boolean" ? "" : ("" + l).trim(), l = e != null ? e.hasOwnProperty("viewTransitionClass") ? e.viewTransitionClass : e.hasOwnProperty("view-transition-class") ? e["view-transition-class"] : null : null, t.viewTransitionClass = l == null || typeof l == "boolean" ? "" : ("" + l).trim(), t.display === "inline-block" && (e == null ? t.display = t.margin = "" : (l = e.display, t.display = l == null || typeof l == "boolean" ? "" : l, l = e.margin, l != null ? t.margin = l : (l = e.hasOwnProperty("marginTop") ? e.marginTop : e["margin-top"], t.marginTop = l == null || typeof l == "boolean" ? "" : l, e = e.hasOwnProperty("marginBottom") ? e.marginBottom : e["margin-bottom"], t.marginBottom = e == null || typeof e == "boolean" ? "" : e)));
  }
  function Wv(t, e, l) {
    return l = l.ownerDocument.defaultView, {
      rect: t,
      abs: e.position === "absolute" || e.position === "fixed",
      clip: e.clipPath !== "none" || e.overflow !== "visible" || e.filter !== "none" || e.mask !== "none" || e.mask !== "none" || e.borderRadius !== "0px",
      view: 0 <= t.bottom && 0 <= t.right && t.top <= l.innerHeight && t.left <= l.innerWidth
    };
  }
  function Io(t) {
    var e = t.getBoundingClientRect(), l = getComputedStyle(t);
    return Wv(e, l, t);
  }
  function Fv(t) {
    return t.documentElement.clientHeight;
  }
  function $v(t) {
    this.addEventListener("load", t), this.addEventListener("error", t);
  }
  function Pv(t, e, l, a, n, i, c, r, v) {
    var z = e.nodeType === 9 ? e : e.ownerDocument;
    try {
      var C = z.startViewTransition({
        update: function() {
          var E = z.defaultView, M = E.navigation && E.navigation.transition, k = z.fonts.status;
          a();
          var tt = [];
          if (k === "loaded" && (Fv(z), z.fonts.status === "loading" && tt.push(z.fonts.ready)), k = tt.length, t !== null)
            for (var vt = t.suspenseyImages, x = 0, b = 0; b < vt.length; b++) {
              var O = vt[b];
              if (!O.complete) {
                var H = O.getBoundingClientRect();
                if (0 < H.bottom && 0 < H.right && H.top < E.innerHeight && H.left < E.innerWidth) {
                  if (x += Gm(O), x > Ss) {
                    tt.length = k;
                    break;
                  }
                  O = new Promise(
                    $v.bind(O)
                  ), tt.push(O);
                }
              }
            }
          if (0 < tt.length)
            return E = Promise.race([
              Promise.all(tt),
              new Promise(function(W) {
                return setTimeout(W, 500);
              })
            ]).then(n, n), (M ? Promise.allSettled([M.finished, E]) : E).then(i, i);
          if (n(), M)
            return M.finished.then(
              i,
              i
            );
          i();
        },
        types: l
      });
      z.__reactViewTransition = C;
      var w = [];
      return C.ready.then(
        function() {
          for (var E = z.documentElement.getAnimations({
            subtree: !0
          }), M = 0; M < E.length; M++) {
            var k = E[M], tt = k.effect, vt = tt.pseudoElement;
            if (vt != null && vt.startsWith("::view-transition")) {
              w.push(k), k = tt.getKeyframes();
              for (var x = vt = void 0, b = !0, O = 0; O < k.length; O++) {
                var H = k[O], W = H.width;
                if (vt === void 0) vt = W;
                else if (vt !== W) {
                  b = !1;
                  break;
                }
                if (W = H.height, x === void 0) x = W;
                else if (x !== W) {
                  b = !1;
                  break;
                }
                delete H.width, delete H.height, H.transform === "none" && delete H.transform;
              }
              b && vt !== void 0 && x !== void 0 && (tt.setKeyframes(k), b = getComputedStyle(
                tt.target,
                tt.pseudoElement
              ), b.width !== vt || b.height !== x) && (b = k[0], b.width = vt, b.height = x, b = k[k.length - 1], b.width = vt, b.height = x, tt.setKeyframes(k));
            }
          }
          c();
        },
        function(E) {
          z.__reactViewTransition === C && (z.__reactViewTransition = null);
          try {
            if (typeof E == "object" && E !== null)
              switch (E.name) {
                case "InvalidStateError":
                  (E.message === "View transition was skipped because document visibility state is hidden." || E.message === "Skipping view transition because document visibility state has become hidden." || E.message === "Skipping view transition because viewport size changed." || E.message === "Transition was aborted because of invalid state") && (E = null);
              }
            E !== null && v(E);
          } finally {
            a(), n(), c();
          }
        }
      ), C.finished.finally(function() {
        for (var E = 0; E < w.length; E++)
          w[E].cancel();
        z.__reactViewTransition === C && (z.__reactViewTransition = null), r();
      }), C;
    } catch {
      return a(), n(), c(), null;
    }
  }
  function Ja(t, e) {
    this._scope = document.documentElement, this._selector = "::view-transition-" + t + "(" + e + ")";
  }
  Ja.prototype.animate = function(t, e) {
    return e = typeof e == "number" ? { duration: e } : Z({}, e), e.pseudoElement = this._selector, this._scope.animate(t, e);
  }, Ja.prototype.getAnimations = function() {
    for (var t = this._scope, e = this._selector, l = t.getAnimations({ subtree: !0 }), a = [], n = 0; n < l.length; n++) {
      var i = l[n].effect;
      i !== null && i.target === t && i.pseudoElement === e && a.push(l[n]);
    }
    return a;
  }, Ja.prototype.getComputedStyle = function() {
    return getComputedStyle(this._scope, this._selector);
  };
  function bm(t) {
    return {
      name: t,
      group: new Ja("group", t),
      imagePair: new Ja("image-pair", t),
      old: new Ja("old", t),
      new: new Ja("new", t)
    };
  }
  function Be(t) {
    this._fragmentFiber = t, this._observers = this._eventListeners = null;
  }
  Be.prototype.addEventListener = function(t, e, l) {
    var a = null, n = null;
    if (!(l != null && typeof l != "boolean" && (a = l.signal || null, a !== null && a.aborted))) {
      this._eventListeners === null && (this._eventListeners = []);
      var i = this._eventListeners;
      if (Em(i, t, e, l) === -1) {
        var c = this, r = e;
        l != null && typeof l != "boolean" && l.once === !0 && (r = function(v) {
          c.removeEventListener(
            t,
            e,
            l
          ), typeof e == "function" ? e.call(this, v) : e.handleEvent(v);
        }), a !== null && (n = c.removeEventListener.bind(
          c,
          t,
          e,
          l
        ), a.addEventListener("abort", n, { once: !0 }), n = a.removeEventListener.bind(a, "abort", n)), a = wn(l), i.push({
          type: t,
          listener: e,
          optionsOrUseCapture: l,
          attachedListener: r,
          cleanup: n
        }), p(
          this._fragmentFiber.child,
          !1,
          ty,
          t,
          r,
          a
        );
      }
      this._eventListeners = i;
    }
  };
  function ty(t, e, l, a) {
    return U(t).addEventListener(
      e,
      l,
      a
    ), !1;
  }
  Be.prototype.removeEventListener = function(t, e, l) {
    var a = this._eventListeners;
    if (a !== null && (e = Em(
      a,
      t,
      e,
      l
    ), e !== -1)) {
      var n = a[e];
      l = n.attachedListener;
      var i = n.cleanup;
      n = wn(n.optionsOrUseCapture), p(
        this._fragmentFiber.child,
        !1,
        ey,
        t,
        l,
        n
      ), a.splice(e, 1), i !== null && i();
    }
  };
  function ey(t, e, l, a) {
    return U(t).removeEventListener(
      e,
      l,
      a
    ), !1;
  }
  function wn(t) {
    return t != null && typeof t != "boolean" && (t.once === !0 || t.signal instanceof AbortSignal) ? { capture: t.capture, passive: t.passive } : t;
  }
  function _m(t) {
    return t == null ? "c=0" : typeof t == "boolean" ? "c=" + (t ? "1" : "0") : "c=" + (t.capture ? "1" : "0");
  }
  function Em(t, e, l, a) {
    if (t.length === 0) return -1;
    a = _m(a);
    for (var n = 0; n < t.length; n++) {
      var i = t[n];
      if (i.type === e && i.listener === l && _m(i.optionsOrUseCapture) === a)
        return n;
    }
    return -1;
  }
  Be.prototype.dispatchEvent = function(t) {
    var e = A(
      this._fragmentFiber
    );
    if (e === null) return !0;
    e = U(e);
    var l = this._eventListeners;
    if (l !== null && 0 < l.length || !t.bubbles) {
      var a = e.nodeType === 9 ? e.createComment("") : document.createTextNode("");
      if (l)
        for (var n = 0; n < l.length; n++) {
          var i = l[n];
          a.addEventListener(
            i.type,
            i.attachedListener,
            wn(i.optionsOrUseCapture)
          );
        }
      if (e.appendChild(a), t = a.dispatchEvent(t), l)
        for (n = 0; n < l.length; n++)
          i = l[n], a.removeEventListener(
            i.type,
            i.attachedListener,
            wn(i.optionsOrUseCapture)
          );
      return e.removeChild(a), t;
    }
    return e.dispatchEvent(t);
  }, Be.prototype.focus = function(t) {
    p(
      this._fragmentFiber.child,
      !0,
      xm,
      t,
      void 0,
      void 0
    );
  };
  function xm(t, e) {
    return t.tag === 6 ? !1 : (t = U(t), hy(t, e));
  }
  Be.prototype.focusLast = function(t) {
    var e = [];
    p(
      this._fragmentFiber.child,
      !0,
      Wo,
      e,
      void 0,
      void 0
    );
    for (var l = e.length - 1; 0 <= l && !xm(e[l], t); l--) ;
  };
  function Wo(t, e) {
    return e.push(t), !1;
  }
  Be.prototype.blur = function() {
    var t = A(
      this._fragmentFiber
    );
    t !== null && (t = U(t), t = qi(t).activeElement, t !== null && p(
      this._fragmentFiber.child,
      !1,
      ly,
      t,
      void 0,
      void 0
    ));
  };
  function ly(t, e) {
    return t.tag === 6 ? !1 : (t = U(t), t === e || t.contains(e) ? (e.blur(), !0) : !1);
  }
  Be.prototype.observeUsing = function(t) {
    this._observers === null && (this._observers = /* @__PURE__ */ new Set()), this._observers.add(t), p(
      this._fragmentFiber.child,
      !1,
      ay,
      t,
      void 0,
      void 0
    );
  };
  function ay(t, e) {
    return t.tag === 6 || (t = U(t), e.observe(t)), !1;
  }
  Be.prototype.unobserveUsing = function(t) {
    var e = this._observers;
    if (e !== null && e.has(t)) {
      e.delete(t), p(
        this._fragmentFiber.child,
        !1,
        ny,
        t,
        void 0,
        void 0
      );
      for (var l = e = 0; l < cl.length; l++) {
        var a = cl[l];
        a.fragmentInstance === this && a.observer === t ? t.unobserve(a.instance) : cl[e++] = a;
      }
      cl.length = e;
    }
  };
  function ny(t, e) {
    return t.tag === 6 || (t = U(t), e.unobserve(t)), !1;
  }
  var cl = [], Fo = !1;
  function iy(t, e, l) {
    cl.push({
      fragmentInstance: t,
      observer: e,
      instance: l
    }), Fo || (Fo = !0, my(function() {
      Fo = !1;
      var a = cl;
      cl = [];
      for (var n = 0; n < a.length; n++) {
        var i = a[n];
        i.observer.unobserve(i.instance);
      }
    }));
  }
  Be.prototype.getClientRects = function() {
    var t = [];
    return p(
      this._fragmentFiber.child,
      !1,
      uy,
      t,
      void 0,
      void 0
    ), t;
  };
  function uy(t, e) {
    if (t.tag === 6) {
      t = t.stateNode;
      var l = t.ownerDocument.createRange();
      l.selectNodeContents(t), e.push.apply(e, l.getClientRects());
    } else
      t = U(t), e.push.apply(e, t.getClientRects());
    return !1;
  }
  Be.prototype.getRootNode = function(t) {
    var e = A(
      this._fragmentFiber
    );
    return e === null ? this : U(e).getRootNode(t);
  }, Be.prototype.compareDocumentPosition = function(t) {
    var e = A(
      this._fragmentFiber
    );
    if (e === null) return Node.DOCUMENT_POSITION_DISCONNECTED;
    var l = [];
    p(
      this._fragmentFiber.child,
      !1,
      Wo,
      l,
      void 0,
      void 0
    );
    var a = U(e);
    if (l.length === 0) {
      if (l = a, L(this._fragmentFiber)) {
        t: {
          for (e = this._fragmentFiber.return; e !== null; ) {
            if (e.tag === 4) {
              e = e.stateNode.containerInfo;
              break t;
            }
            if (e.tag === 3 || e.tag === 5 || e.tag === 27)
              break;
            e = e.return;
          }
          e = null;
        }
        e != null && (l = e);
      }
      e = this._fragmentFiber;
      var n = a = l.compareDocumentPosition(t);
      return l === t ? n = Node.DOCUMENT_POSITION_CONTAINS : a & Node.DOCUMENT_POSITION_CONTAINED_BY && (l = B(e)[1], l === null ? n = Node.DOCUMENT_POSITION_PRECEDING : (t = U(l).compareDocumentPosition(
        t
      ), n = t === 0 || t & Node.DOCUMENT_POSITION_FOLLOWING ? Node.DOCUMENT_POSITION_FOLLOWING : Node.DOCUMENT_POSITION_PRECEDING)), n |= Node.DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC;
    }
    e = U(l[0]), n = U(l[l.length - 1]);
    var i = L(this._fragmentFiber) ? e.parentElement : a;
    if (i == null)
      return Node.DOCUMENT_POSITION_DISCONNECTED;
    a = i.compareDocumentPosition(e) & Node.DOCUMENT_POSITION_CONTAINED_BY, i = i.compareDocumentPosition(n) & Node.DOCUMENT_POSITION_CONTAINED_BY;
    var c = e.compareDocumentPosition(t), r = n.compareDocumentPosition(t), v = c & Node.DOCUMENT_POSITION_CONTAINED_BY || r & Node.DOCUMENT_POSITION_CONTAINED_BY;
    return r = a && i && c & Node.DOCUMENT_POSITION_FOLLOWING && r & Node.DOCUMENT_POSITION_PRECEDING, e = a && e === t || i && n === t || v || r ? Node.DOCUMENT_POSITION_CONTAINED_BY : !a && e === t || !i && n === t ? Node.DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC : c, e & Node.DOCUMENT_POSITION_DISCONNECTED || e & Node.DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC || sy(
      e,
      this._fragmentFiber,
      l[0],
      l[l.length - 1],
      t
    ) ? e : Node.DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC;
  };
  function sy(t, e, l, a, n) {
    var i = Oa(n);
    if (t & Node.DOCUMENT_POSITION_CONTAINED_BY) {
      if (l = !!i)
        t: {
          for (; i !== null; ) {
            if (i.tag === 7 && (i === e || i.alternate === e)) {
              l = !0;
              break t;
            }
            i = i.return;
          }
          l = !1;
        }
      return l;
    }
    if (t & Node.DOCUMENT_POSITION_CONTAINS) {
      if (i === null)
        return i = n.ownerDocument, n === i || n === i.documentElement || n === i.body;
      t: {
        for (i = e, e = A(e); i !== null; ) {
          if (!(i.tag !== 5 && i.tag !== 3 && i.tag !== 27 || i !== e && i.alternate !== e)) {
            i = !0;
            break t;
          }
          i = i.return;
        }
        i = !1;
      }
      return i;
    }
    return t & Node.DOCUMENT_POSITION_PRECEDING ? ((e = !!i) && !(e = i === l) && (e = it(
      l,
      i,
      V
    ), e === null ? e = !1 : (p(
      e,
      !0,
      F,
      i,
      l
    ), i = J, J = null, e = i !== null)), e) : t & Node.DOCUMENT_POSITION_FOLLOWING ? ((e = !!i) && !(e = i === a) && (e = it(
      a,
      i,
      V
    ), e === null ? e = !1 : (p(
      e,
      !0,
      D,
      i,
      a
    ), i = J, j = J = null, e = i !== null)), e) : !1;
  }
  function zm(t, e) {
    var l = t.ownerDocument.createRange();
    l.selectNodeContents(t), t = l.getBoundingClientRect(), window.scrollTo(
      window.scrollX + t.left,
      e ? window.scrollY + t.top : window.scrollY + t.bottom - window.innerHeight
    );
  }
  Be.prototype.scrollIntoView = function(t) {
    if (typeof t == "object") throw Error(u(566));
    var e = [];
    p(
      this._fragmentFiber.child,
      !1,
      Wo,
      e,
      void 0,
      void 0
    );
    var l = t !== !1;
    if (e.length === 0) {
      var a = B(
        this._fragmentFiber
      );
      if (a = l ? a[1] || a[0] || A(this._fragmentFiber) : a[0] || a[1], a === null) return;
      if (a.tag === 6) {
        t = U(a), zm(t, l);
        return;
      }
      if (a = U(a), a.nodeType !== 9) {
        if (a.nodeType === 11) {
          l = "host" in a ? a.host : null, l !== null && l.scrollIntoView(t);
          return;
        }
        a.scrollIntoView(t);
      }
    }
    for (a = l ? e.length - 1 : 0; a !== (l ? -1 : e.length); ) {
      var n = e[a];
      n.tag === 6 ? (n = U(n), zm(n, l)) : U(n).scrollIntoView(t), a += l ? -1 : 1;
    }
  };
  function cy(t, e) {
    return t = U(t), Tm(t, e), !1;
  }
  function Tm(t, e) {
    t.reactFragments == null && (t.reactFragments = /* @__PURE__ */ new Set()), t.reactFragments.add(e);
  }
  function Om(t, e) {
    var l = e._eventListeners;
    if (l !== null)
      for (var a = 0; a < l.length; a++) {
        var n = l[a];
        t.addEventListener(
          n.type,
          n.attachedListener,
          wn(n.optionsOrUseCapture)
        );
      }
    t.nodeType !== 3 && (l = e._observers, l !== null && l.forEach(function(i) {
      for (var c = 0, r = 0; r < cl.length; r++) {
        var v = cl[r];
        (v.fragmentInstance !== e || v.observer !== i || v.instance !== t) && (cl[c++] = v);
      }
      cl.length = c, i.observe(t);
    }), Tm(t, e));
  }
  function oy(t, e) {
    var l = e._eventListeners;
    if (l !== null)
      for (var a = 0; a < l.length; a++) {
        var n = l[a];
        t.removeEventListener(
          n.type,
          n.attachedListener,
          wn(n.optionsOrUseCapture)
        );
      }
    t.nodeType !== 3 && (l = e._observers, l !== null && l.forEach(function(i) {
      typeof i.rootMargin == "string" ? iy(
        e,
        i,
        t
      ) : i.unobserve(t);
    }), t.reactFragments != null && t.reactFragments.delete(e));
  }
  function $o(t) {
    var e = t.firstChild;
    for (e && e.nodeType === 10 && (e = e.nextSibling); e; ) {
      var l = e;
      switch (e = e.nextSibling, l.nodeName) {
        case "HTML":
        case "HEAD":
        case "BODY":
          $o(l), su(l);
          continue;
        case "SCRIPT":
        case "STYLE":
          continue;
        case "LINK":
          if (l.rel.toLowerCase() === "stylesheet") continue;
      }
      t.removeChild(l);
    }
  }
  function ry(t, e, l, a) {
    for (; t.nodeType === 1; ) {
      var n = l;
      if (t.nodeName.toLowerCase() !== e.toLowerCase()) {
        if (!a && (t.nodeName !== "INPUT" || t.type !== "hidden"))
          break;
      } else if (a) {
        if (!t[ei])
          switch (e) {
            case "meta":
              if (!t.hasAttribute("itemprop")) break;
              return t;
            case "link":
              if (i = t.getAttribute("rel"), i === "stylesheet" && t.hasAttribute("data-precedence"))
                break;
              if (i !== n.rel || t.getAttribute("href") !== (n.href == null || n.href === "" ? null : n.href) || t.getAttribute("crossorigin") !== (n.crossOrigin == null ? null : n.crossOrigin) || t.getAttribute("title") !== (n.title == null ? null : n.title))
                break;
              return t;
            case "style":
              if (t.hasAttribute("data-precedence")) break;
              return t;
            case "script":
              if (i = t.getAttribute("src"), (i !== (n.src == null ? null : n.src) || t.getAttribute("type") !== (n.type == null ? null : n.type) || t.getAttribute("crossorigin") !== (n.crossOrigin == null ? null : n.crossOrigin)) && i && t.hasAttribute("async") && !t.hasAttribute("itemprop"))
                break;
              return t;
            default:
              return t;
          }
      } else if (e === "input" && t.type === "hidden") {
        var i = n.name == null ? null : "" + n.name;
        if (n.type === "hidden" && t.getAttribute("name") === i)
          return t;
      } else return t;
      if (t = We(t.nextSibling), t === null) break;
    }
    return null;
  }
  function fy(t, e, l) {
    if (e === "") return null;
    for (; t.nodeType !== 3; )
      if ((t.nodeType !== 1 || t.nodeName !== "INPUT" || t.type !== "hidden") && !l || (t = We(t.nextSibling), t === null)) return null;
    return t;
  }
  function Nm(t, e) {
    for (; t.nodeType !== 8; )
      if ((t.nodeType !== 1 || t.nodeName !== "INPUT" || t.type !== "hidden") && !e || (t = We(t.nextSibling), t === null)) return null;
    return t;
  }
  function Po(t) {
    return t.data === "$?" || t.data === "$~";
  }
  function tr(t) {
    return t.data === "$!" || t.data === "$?" && t.ownerDocument.readyState !== "loading";
  }
  function dy(t, e) {
    var l = t.ownerDocument;
    if (t.data === "$~") t._reactRetry = e;
    else if (t.data !== "$?" || l.readyState !== "loading")
      e();
    else {
      var a = function() {
        e(), l.removeEventListener("DOMContentLoaded", a);
      };
      l.addEventListener("DOMContentLoaded", a), t._reactRetry = a;
    }
  }
  function We(t) {
    for (; t != null; t = t.nextSibling) {
      var e = t.nodeType;
      if (e === 1 || e === 3) break;
      if (e === 8) {
        if (e = t.data, e === "$" || e === "$!" || e === "$?" || e === "$~" || e === "&" || e === "F!" || e === "F")
          break;
        if (e === "/$" || e === "/&") return null;
      }
    }
    return t;
  }
  var er = null;
  function jm(t) {
    t = t.nextSibling;
    for (var e = 0; t; ) {
      if (t.nodeType === 8) {
        var l = t.data;
        if (l === "/$" || l === "/&") {
          if (e === 0)
            return We(t.nextSibling);
          e--;
        } else
          l !== "$" && l !== "$!" && l !== "$?" && l !== "$~" && l !== "&" || e++;
      }
      t = t.nextSibling;
    }
    return null;
  }
  function Mm(t) {
    t = t.previousSibling;
    for (var e = 0; t; ) {
      if (t.nodeType === 8) {
        var l = t.data;
        if (l === "$" || l === "$!" || l === "$?" || l === "$~" || l === "&") {
          if (e === 0) return t;
          e--;
        } else l !== "/$" && l !== "/&" || e++;
      }
      t = t.previousSibling;
    }
    return null;
  }
  function hy(t, e) {
    function l() {
      a = !0;
    }
    if (t.ownerDocument.activeElement === t) return !0;
    var a = !1;
    try {
      t.ownerDocument.addEventListener("focus", l, !0), (t.focus || HTMLElement.prototype.focus).call(t, e);
    } finally {
      t.ownerDocument.removeEventListener("focus", l, !0);
    }
    return a;
  }
  function my(t) {
    gm(function() {
      gm(function(e) {
        return t(e);
      });
    });
  }
  function Am(t, e, l) {
    switch (e = qi(l), t) {
      case "html":
        if (t = e.documentElement, !t) throw Error(u(452));
        return t;
      case "head":
        if (t = e.head, !t) throw Error(u(453));
        return t;
      case "body":
        if (t = e.body, !t) throw Error(u(454));
        return t;
      default:
        throw Error(u(451));
    }
  }
  function Cm(t, e, l) {
    for (var a in l) {
      var n = l[a];
      l.hasOwnProperty(a) && n != null && wt(t, e, a, null, Qv, n);
    }
    l.dangerouslySetInnerHTML != null && (t.textContent = ""), t.onclick === dl && (t.onclick = null), su(t);
  }
  function lr(t) {
    for (var e = t.attributes; e.length; )
      t.removeAttributeNode(e[0]);
    su(t);
  }
  var Fe = /* @__PURE__ */ new Map(), Dm = /* @__PURE__ */ new Set();
  function Bi(t) {
    if (typeof t.getRootNode == "function") {
      var e = t.getRootNode();
      if (e.nodeType === 9 || e.nodeType === 11) return e;
    }
    return t.nodeType === 9 ? t : t.ownerDocument;
  }
  var Ql = dt.d;
  dt.d = {
    f: gy,
    r: vy,
    D: yy,
    C: py,
    L: Sy,
    m: by,
    X: Ey,
    S: _y,
    M: xy
  };
  function gy() {
    var t = Ql.f(), e = rs();
    return t || e;
  }
  function vy(t) {
    var e = tn(t);
    e !== null && e.tag === 5 && e.type === "form" ? Ud(e) : Ql.r(t);
  }
  var qn = typeof document > "u" ? null : document;
  function Rm(t, e, l) {
    var a = qn;
    if (a && typeof e == "string" && e) {
      var n = Qe(e);
      n = 'link[rel="' + t + '"][href="' + n + '"]', typeof l == "string" && (n += '[crossorigin="' + l + '"]'), Dm.has(n) || (Dm.add(n), t = { rel: t, crossOrigin: l, href: e }, a.querySelector(n) === null && (e = a.createElement("link"), he(e, "link", t), le(e), a.head.appendChild(e)));
    }
  }
  function yy(t) {
    Ql.D(t), Rm("dns-prefetch", t, null);
  }
  function py(t, e) {
    Ql.C(t, e), Rm("preconnect", t, e);
  }
  function Sy(t, e, l) {
    Ql.L(t, e, l);
    var a = qn;
    if (a && t && e) {
      var n = 'link[rel="preload"][as="' + Qe(e) + '"]';
      e === "image" && l && l.imageSrcSet ? (n += '[imagesrcset="' + Qe(
        l.imageSrcSet
      ) + '"]', typeof l.imageSizes == "string" && (n += '[imagesizes="' + Qe(
        l.imageSizes
      ) + '"]')) : n += '[href="' + Qe(t) + '"]';
      var i = n;
      switch (e) {
        case "style":
          i = Bn(t);
          break;
        case "script":
          i = Ln(t);
      }
      if (!(Fe.has(i) || (t = Z(
        {
          rel: "preload",
          href: e === "image" && l && l.imageSrcSet ? void 0 : t,
          as: e
        },
        l
      ), Fe.set(i, t), a.querySelector(n) !== null || e === "style" && a.querySelector(Li(i)) || e === "script" && a.querySelector(Gi(i))))) {
        var c = a.createElement("link");
        he(c, "link", t), e === "style" && (c[uu] = !0, c.onload = c.onerror = function() {
          Zr(c);
        }), le(c), a.head.appendChild(c);
      }
    }
  }
  function by(t, e) {
    Ql.m(t, e);
    var l = qn;
    if (l && t) {
      var a = e && typeof e.as == "string" ? e.as : "script", n = 'link[rel="modulepreload"][as="' + Qe(a) + '"][href="' + Qe(t) + '"]', i = n;
      switch (a) {
        case "audioworklet":
        case "paintworklet":
        case "serviceworker":
        case "sharedworker":
        case "worker":
        case "script":
          i = Ln(t);
      }
      if (!Fe.has(i) && (t = Z({ rel: "modulepreload", href: t }, e), Fe.set(i, t), l.querySelector(n) === null)) {
        switch (a) {
          case "audioworklet":
          case "paintworklet":
          case "serviceworker":
          case "sharedworker":
          case "worker":
          case "script":
            if (l.querySelector(Gi(i)))
              return;
        }
        a = l.createElement("link"), he(a, "link", t), le(a), l.head.appendChild(a);
      }
    }
  }
  function _y(t, e, l) {
    Ql.S(t, e, l);
    var a = qn;
    if (a && t) {
      var n = en(a).hoistableStyles, i = Bn(t);
      e = e || "default";
      var c = n.get(i);
      if (!c) {
        var r = { loading: 0, preload: null };
        if (c = a.querySelector(
          Li(i)
        ))
          r.loading = 5;
        else {
          t = Z(
            { rel: "stylesheet", href: t, "data-precedence": e },
            l
          ), (l = Fe.get(i)) && ar(t, l);
          var v = c = a.createElement("link");
          le(v), he(v, "link", t), v._p = new Promise(function(z, C) {
            v.onload = z, v.onerror = C;
          }), v.addEventListener("load", function() {
            r.loading |= 1;
          }), v.addEventListener("error", function() {
            r.loading |= 2;
          }), r.loading |= 4, ys(c, e, a);
        }
        c = {
          type: "stylesheet",
          instance: c,
          count: 1,
          state: r
        }, n.set(i, c);
      }
    }
  }
  function Ey(t, e) {
    Ql.X(t, e);
    var l = qn;
    if (l && t) {
      var a = en(l).hoistableScripts, n = Ln(t), i = a.get(n);
      i || (i = l.querySelector(Gi(n)), i || (t = Z({ src: t, async: !0 }, e), (e = Fe.get(n)) && nr(t, e), i = l.createElement("script"), le(i), he(i, "link", t), l.head.appendChild(i)), i = {
        type: "script",
        instance: i,
        count: 1,
        state: null
      }, a.set(n, i));
    }
  }
  function xy(t, e) {
    Ql.M(t, e);
    var l = qn;
    if (l && t) {
      var a = en(l).hoistableScripts, n = Ln(t), i = a.get(n);
      i || (i = l.querySelector(Gi(n)), i || (t = Z({ src: t, async: !0, type: "module" }, e), (e = Fe.get(n)) && nr(t, e), i = l.createElement("script"), le(i), he(i, "link", t), l.head.appendChild(i)), i = {
        type: "script",
        instance: i,
        count: 1,
        state: null
      }, a.set(n, i));
    }
  }
  function Um(t, e, l, a) {
    var n = (n = Ye.current) ? Bi(n) : null;
    if (!n) throw Error(u(446));
    switch (t) {
      case "meta":
      case "title":
        return null;
      case "style":
        return typeof l.precedence == "string" && typeof l.href == "string" ? (l = Bn(l.href), e = en(
          n
        ).hoistableStyles, a = e.get(l), a || (a = {
          type: "style",
          instance: null,
          count: 0,
          state: null
        }, e.set(l, a)), a) : { type: "void", instance: null, count: 0, state: null };
      case "link":
        if (l.rel === "stylesheet" && typeof l.href == "string" && typeof l.precedence == "string") {
          t = Bn(l.href);
          var i = en(
            n
          ).hoistableStyles, c = i.get(t);
          if (c || (n = n.ownerDocument || n, c = {
            type: "stylesheet",
            instance: null,
            count: 0,
            state: { loading: 0, preload: null }
          }, i.set(t, c), (i = n.querySelector(
            Li(t)
          )) ? i._p || (c.instance = i, c.state.loading = 5) : (i = Fe.get(t), i || (i = {
            rel: "preload",
            as: "style",
            href: l.href,
            crossOrigin: l.crossOrigin,
            integrity: l.integrity,
            media: l.media,
            hrefLang: l.hrefLang,
            referrerPolicy: l.referrerPolicy
          }, Fe.set(t, i)), zy(
            n,
            t,
            i,
            c.state
          ))), e && a === null)
            throw Error(u(528, ""));
          return c;
        }
        if (e && a !== null)
          throw Error(u(529, ""));
        return null;
      case "script":
        return e = l.async, l = l.src, typeof l == "string" && e && typeof e != "function" && typeof e != "symbol" ? (l = Ln(l), e = en(
          n
        ).hoistableScripts, a = e.get(l), a || (a = {
          type: "script",
          instance: null,
          count: 0,
          state: null
        }, e.set(l, a)), a) : { type: "void", instance: null, count: 0, state: null };
      default:
        throw Error(u(444, t));
    }
  }
  function Bn(t) {
    return 'href="' + Qe(t) + '"';
  }
  function Li(t) {
    return 'link[rel="stylesheet"][' + t + "]";
  }
  function Hm(t) {
    return Z({}, t, {
      "data-precedence": t.precedence,
      precedence: null
    });
  }
  function zy(t, e, l, a) {
    if (e = t.querySelector(
      'link[rel="preload"][as="style"][' + e + "]"
    )) {
      if (e[uu] !== !0) {
        a.loading = 1;
        return;
      }
    } else
      e = t.createElement("link"), e[uu] = !0, e.onload = e.onerror = Zr.bind(null, e), he(e, "link", l), le(e), t.head.appendChild(e);
    a.preload = e, e.addEventListener("load", function() {
      return a.loading |= 1;
    }), e.addEventListener("error", function() {
      return a.loading |= 2;
    });
  }
  function Ln(t) {
    return '[src="' + Qe(t) + '"]';
  }
  function Gi(t) {
    return "script[async]" + t;
  }
  function wm(t, e, l) {
    if (e.count++, e.instance === null)
      switch (e.type) {
        case "style":
          var a = t.querySelector(
            'style[data-href~="' + Qe(l.href) + '"]'
          );
          if (a)
            return e.instance = a, le(a), a;
          var n = Z({}, l, {
            "data-href": l.href,
            "data-precedence": l.precedence,
            href: null,
            precedence: null
          });
          return a = (t.ownerDocument || t).createElement(
            "style"
          ), le(a), he(a, "style", n), ys(a, l.precedence, t), e.instance = a;
        case "stylesheet":
          n = Bn(l.href);
          var i = t.querySelector(
            Li(n)
          );
          if (i)
            return e.state.loading |= 4, e.instance = i, le(i), i;
          a = Hm(l), (n = Fe.get(n)) && ar(a, n), i = (t.ownerDocument || t).createElement("link"), le(i);
          var c = i;
          return c._p = new Promise(function(r, v) {
            c.onload = r, c.onerror = v;
          }), he(i, "link", a), e.state.loading |= 4, ys(i, l.precedence, t), e.instance = i;
        case "script":
          return i = Ln(l.src), (n = t.querySelector(
            Gi(i)
          )) ? (e.instance = n, le(n), n) : (a = l, (n = Fe.get(i)) && (a = Z({}, l), nr(a, n)), t = t.ownerDocument || t, n = t.createElement("script"), le(n), he(n, "link", a), t.head.appendChild(n), e.instance = n);
        case "void":
          return null;
        default:
          throw Error(u(443, e.type));
      }
    else
      e.type === "stylesheet" && (e.state.loading & 4) === 0 && (a = e.instance, e.state.loading |= 4, ys(a, l.precedence, t));
    return e.instance;
  }
  function ys(t, e, l) {
    for (var a = l.querySelectorAll(
      'link[rel="stylesheet"][data-precedence],style[data-precedence]'
    ), n = a.length ? a[a.length - 1] : null, i = n, c = 0; c < a.length; c++) {
      var r = a[c];
      if (r.dataset.precedence === e) i = r;
      else if (i !== n) break;
    }
    i ? i.parentNode.insertBefore(t, i.nextSibling) : (e = l.nodeType === 9 ? l.head : l, e.insertBefore(t, e.firstChild));
  }
  function ar(t, e) {
    t.crossOrigin == null && (t.crossOrigin = e.crossOrigin), t.referrerPolicy == null && (t.referrerPolicy = e.referrerPolicy), t.title == null && (t.title = e.title);
  }
  function nr(t, e) {
    t.crossOrigin == null && (t.crossOrigin = e.crossOrigin), t.referrerPolicy == null && (t.referrerPolicy = e.referrerPolicy), t.integrity == null && (t.integrity = e.integrity);
  }
  var ps = null;
  function qm(t, e, l) {
    if (ps === null) {
      var a = /* @__PURE__ */ new Map(), n = ps = /* @__PURE__ */ new Map();
      n.set(l, a);
    } else
      n = ps, a = n.get(l), a || (a = /* @__PURE__ */ new Map(), n.set(l, a));
    if (a.has(t)) return a;
    for (a.set(t, null), l = l.getElementsByTagName(t), n = 0; n < l.length; n++) {
      var i = l[n];
      if (!(i[ei] || i[ce] || t === "link" && i.getAttribute("rel") === "stylesheet") && i.namespaceURI !== "http://www.w3.org/2000/svg") {
        var c = i.getAttribute(e) || "";
        c = t + c;
        var r = a.get(c);
        r ? r.push(i) : a.set(c, [i]);
      }
    }
    return a;
  }
  function ir(t, e, l) {
    t = t.ownerDocument || t, t.head.insertBefore(
      l,
      e === "title" ? t.querySelector("head > title") : null
    );
  }
  function Ty(t, e, l) {
    if (l === 1 || e.itemProp != null) return !1;
    switch (t) {
      case "meta":
      case "title":
        return !0;
      case "style":
        if (typeof e.precedence != "string" || typeof e.href != "string" || e.href === "")
          break;
        return !0;
      case "link":
        if (typeof e.rel != "string" || typeof e.href != "string" || e.href === "" || e.onLoad || e.onError)
          break;
        switch (e.rel) {
          case "stylesheet":
            return t = e.disabled, typeof e.precedence == "string" && t == null;
          default:
            return !0;
        }
      case "script":
        if (e.async && typeof e.async != "function" && typeof e.async != "symbol" && !e.onLoad && !e.onError && e.src && typeof e.src == "string")
          return !0;
    }
    return !1;
  }
  function Bm(t, e) {
    return t === "img" && e.src != null && e.src !== "" && e.onLoad == null && e.loading !== "lazy";
  }
  function Lm(t) {
    return !(t.type === "stylesheet" && (t.state.loading & 3) === 0);
  }
  function Gm(t) {
    return (t.width || 100) * (t.height || 100) * (typeof devicePixelRatio == "number" ? devicePixelRatio : 1) * 0.25;
  }
  function Ym(t, e) {
    typeof e.decode == "function" && (t.imgCount++, e.complete || (t.imgBytes += Gm(e), t.suspenseyImages.push(e)), t = jy.bind(t), e.decode().then(t, t));
  }
  function Oy(t, e, l, a) {
    if (l.type === "stylesheet" && (typeof a.media != "string" || matchMedia(a.media).matches !== !1) && (l.state.loading & 4) === 0) {
      if (l.instance === null) {
        var n = Bn(a.href), i = e.querySelector(
          Li(n)
        );
        if (i) {
          e = i._p, e !== null && typeof e == "object" && typeof e.then == "function" && (t.count++, t = Yi.bind(t), e.then(t, t)), l.state.loading |= 4, l.instance = i, le(i);
          return;
        }
        i = e.ownerDocument || e, a = Hm(a), (n = Fe.get(n)) && ar(a, n), i = i.createElement("link"), le(i);
        var c = i;
        c._p = new Promise(function(r, v) {
          c.onload = r, c.onerror = v;
        }), he(i, "link", a), l.instance = i;
      }
      t.stylesheets === null && (t.stylesheets = /* @__PURE__ */ new Map()), t.stylesheets.set(l, e), (e = l.state.preload) && (l.state.loading & 3) === 0 && (t.count++, l = Yi.bind(t), e.addEventListener("load", l), e.addEventListener("error", l));
    }
  }
  var Ss = 0;
  function Ny(t, e) {
    return t.stylesheets && t.count === 0 && _s(t, t.stylesheets), 0 < t.count || 0 < t.imgCount ? function(l) {
      var a = setTimeout(function() {
        if (t.stylesheets && _s(t, t.stylesheets), t.unsuspend) {
          var i = t.unsuspend;
          t.unsuspend = null, i();
        }
      }, 6e4 + e);
      0 < t.imgBytes && Ss === 0 && (Ss = 62500 * Zv());
      var n = setTimeout(
        function() {
          if (t.waitingForImages = !1, t.count === 0 && (t.stylesheets && _s(t, t.stylesheets), t.unsuspend)) {
            var i = t.unsuspend;
            t.unsuspend = null, i();
          }
        },
        (t.imgBytes > Ss ? 50 : 800) + e
      );
      return t.unsuspend = l, function() {
        t.unsuspend = null, clearTimeout(a), clearTimeout(n);
      };
    } : null;
  }
  function Vm(t) {
    if (t.count === 0 && (t.imgCount === 0 || !t.waitingForImages)) {
      if (t.stylesheets) _s(t, t.stylesheets);
      else if (t.unsuspend) {
        var e = t.unsuspend;
        t.unsuspend = null, e();
      }
    }
  }
  function Yi() {
    this.count--, Vm(this);
  }
  function jy() {
    this.imgCount--, Vm(this);
  }
  var bs = null;
  function _s(t, e) {
    t.stylesheets = null, t.unsuspend !== null && (t.count++, bs = /* @__PURE__ */ new Map(), e.forEach(My, t), bs = null, Yi.call(t));
  }
  function My(t, e) {
    if (!(e.state.loading & 4)) {
      var l = bs.get(t);
      if (l) var a = l.get(null);
      else {
        l = /* @__PURE__ */ new Map(), bs.set(t, l);
        for (var n = t.querySelectorAll(
          "link[data-precedence],style[data-precedence]"
        ), i = 0; i < n.length; i++) {
          var c = n[i];
          (c.nodeName === "LINK" || c.getAttribute("media") !== "not all") && (l.set(c.dataset.precedence, c), a = c);
        }
        a && l.set(null, a);
      }
      n = e.instance, c = n.getAttribute("data-precedence"), i = l.get(c) || a, i === a && l.set(null, n), l.set(c, n), this.count++, a = Yi.bind(this), n.addEventListener("load", a), n.addEventListener("error", a), i ? i.parentNode.insertBefore(n, i.nextSibling) : (t = t.nodeType === 9 ? t.head : t, t.insertBefore(n, t.firstChild)), e.state.loading |= 4;
    }
  }
  var Gn = {
    $$typeof: $,
    Provider: null,
    Consumer: null,
    _currentValue: Pe,
    _currentValue2: Pe,
    _threadCount: 0
  };
  function Ay(t, e, l, a, n, i, c, r, v) {
    this.tag = 1, this.containerInfo = t, this.pingCache = this.current = this.pendingChildren = null, this.timeoutHandle = -1, this.callbackNode = this.next = this.pendingContext = this.context = this.cancelPendingCommit = null, this.callbackPriority = 0, this.expirationTimes = ll(-1), this.entangledLanes = this.shellSuspendCounter = this.errorRecoveryDisabledLanes = this.expiredLanes = this.warmLanes = this.pingedLanes = this.suspendedLanes = this.pendingLanes = 0, this.entanglements = ll(0), this.hiddenUpdates = ll(null), this.identifierPrefix = a, this.onUncaughtError = n, this.onCaughtError = i, this.onRecoverableError = c, this.pooledCache = null, this.pooledCacheLanes = 0, this.formState = v, this.transitionTypes = null, this.incompleteTransitions = /* @__PURE__ */ new Map();
  }
  function Qm(t, e, l, a, n, i, c, r, v, z, C, w) {
    return t = new Ay(
      t,
      e,
      l,
      c,
      v,
      z,
      C,
      w,
      r
    ), e = 1, i === !0 && (e |= 24), i = ze(3, null, null, e), t.current = i, i.stateNode = t, e = Sc(), e.refCount++, t.pooledCache = e, e.refCount++, i.memoizedState = {
      element: a,
      isDehydrated: l,
      cache: e
    }, xc(i), t;
  }
  function Xm(t) {
    return t ? (t = dn, t) : dn;
  }
  function Zm(t, e, l, a, n, i) {
    n = Xm(n), a.context === null ? a.context = n : a.pendingContext = n, a = na(e), a.payload = { element: l }, i = i === void 0 ? null : i, i !== null && (a.callback = i), l = ia(t, a, e), l !== null && (je(l, t, e), pi(l, t, e));
  }
  function Km(t, e) {
    if (t = t.memoizedState, t !== null && t.dehydrated !== null) {
      var l = t.retryLane;
      t.retryLane = l !== 0 && l < e ? l : e;
    }
  }
  function ur(t, e) {
    Km(t, e), (t = t.alternate) && Km(t, e);
  }
  function Jm(t) {
    if (t.tag === 13 || t.tag === 31) {
      var e = Aa(t, 67108864);
      e !== null && je(e, t, 67108864), ur(t, 67108864);
    }
  }
  function km(t) {
    if (t.tag === 13 || t.tag === 31) {
      var e = qe();
      e = Ls(e);
      var l = Aa(t, e);
      l !== null && je(l, t, e), ur(t, e);
    }
  }
  var Yn = !0;
  function Cy(t, e, l, a) {
    var n = et.T;
    et.T = null;
    var i = dt.p;
    try {
      dt.p = 2, sr(t, e, l, a);
    } finally {
      dt.p = i, et.T = n;
    }
  }
  function Dy(t, e, l, a) {
    var n = et.T;
    et.T = null;
    var i = dt.p;
    try {
      dt.p = 8, sr(t, e, l, a);
    } finally {
      dt.p = i, et.T = n;
    }
  }
  function sr(t, e, l, a) {
    if (Yn) {
      var n = cr(a);
      if (n === null)
        Vo(
          t,
          e,
          a,
          Es,
          l
        ), Wm(t, a);
      else if (Uy(
        n,
        t,
        e,
        l,
        a
      ))
        a.stopPropagation();
      else if (Wm(t, a), e & 4 && -1 < Ry.indexOf(t)) {
        for (; n !== null; ) {
          var i = tn(n);
          if (i !== null)
            switch (i.tag) {
              case 3:
                if (i = i.stateNode, i.current.memoizedState.isDehydrated) {
                  var c = rl(i.pendingLanes);
                  if (c !== 0) {
                    var r = i;
                    for (r.pendingLanes |= 2, r.entangledLanes |= 2; c; ) {
                      var v = 1 << 31 - Pt(c);
                      r.entanglements[1] |= v, c &= ~v;
                    }
                    El(i), (Dt & 6) === 0 && (ss = ve() + 500, Ui(0));
                  }
                }
                break;
              case 31:
              case 13:
                r = Aa(i, 2), r !== null && je(r, i, 2), rs(), ur(i, 2);
            }
          if (i = cr(a), i === null && Vo(
            t,
            e,
            a,
            Es,
            l
          ), i === n) break;
          n = i;
        }
        n !== null && a.stopPropagation();
      } else
        Vo(
          t,
          e,
          a,
          null,
          l
        );
    }
  }
  function cr(t) {
    return t = Ks(t), or(t);
  }
  var Es = null;
  function or(t) {
    if (Es = null, t = Oa(t), t !== null) {
      var e = m(t);
      if (e === null) t = null;
      else {
        var l = e.tag;
        if (l === 13) {
          if (t = g(e), t !== null) return t;
          t = null;
        } else if (l === 31) {
          if (t = _(e), t !== null) return t;
          t = null;
        } else if (l === 3) {
          if (e.stateNode.current.memoizedState.isDehydrated)
            return e.tag === 3 ? e.stateNode.containerInfo : null;
          t = null;
        } else e !== t && (t = null);
      }
    }
    return Es = t, null;
  }
  function Im(t) {
    switch (t) {
      case "beforetoggle":
      case "cancel":
      case "click":
      case "close":
      case "contextmenu":
      case "copy":
      case "cut":
      case "auxclick":
      case "dblclick":
      case "dragend":
      case "dragstart":
      case "drop":
      case "focusin":
      case "focusout":
      case "input":
      case "invalid":
      case "keydown":
      case "keypress":
      case "keyup":
      case "mousedown":
      case "mouseup":
      case "paste":
      case "pause":
      case "play":
      case "pointercancel":
      case "pointerdown":
      case "pointerup":
      case "ratechange":
      case "reset":
      case "seeked":
      case "submit":
      case "toggle":
      case "touchcancel":
      case "touchend":
      case "touchstart":
      case "volumechange":
      case "change":
      case "selectionchange":
      case "textInput":
      case "compositionstart":
      case "compositionend":
      case "compositionupdate":
      case "beforeblur":
      case "afterblur":
      case "beforeinput":
      case "blur":
      case "fullscreenchange":
      case "fullscreenerror":
      case "focus":
      case "hashchange":
      case "popstate":
      case "select":
      case "selectstart":
        return 2;
      case "drag":
      case "dragenter":
      case "dragexit":
      case "dragleave":
      case "dragover":
      case "mousemove":
      case "mouseout":
      case "mouseover":
      case "pointermove":
      case "pointerout":
      case "pointerover":
      case "resize":
      case "scroll":
      case "touchmove":
      case "wheel":
      case "mouseenter":
      case "mouseleave":
      case "pointerenter":
      case "pointerleave":
        return 8;
      case "message":
        switch (Hs()) {
          case lu:
            return 2;
          case au:
            return 8;
          case Ea:
          case ws:
            return 32;
          case nu:
            return 268435456;
          default:
            return 32;
        }
      default:
        return 32;
    }
  }
  var rr = !1, ya = null, pa = null, Sa = null, Vi = /* @__PURE__ */ new Map(), Qi = /* @__PURE__ */ new Map(), ba = [], Ry = "mousedown mouseup touchcancel touchend touchstart auxclick dblclick pointercancel pointerdown pointerup dragend dragstart drop compositionend compositionstart keydown keypress keyup input textInput copy cut paste click change contextmenu reset".split(
    " "
  );
  function Wm(t, e) {
    switch (t) {
      case "focusin":
      case "focusout":
        ya = null;
        break;
      case "dragenter":
      case "dragleave":
        pa = null;
        break;
      case "mouseover":
      case "mouseout":
        Sa = null;
        break;
      case "pointerover":
      case "pointerout":
        Vi.delete(e.pointerId);
        break;
      case "gotpointercapture":
      case "lostpointercapture":
        Qi.delete(e.pointerId);
    }
  }
  function Xi(t, e, l, a, n, i) {
    return t === null || t.nativeEvent !== i ? (t = {
      blockedOn: e,
      domEventName: l,
      eventSystemFlags: a,
      nativeEvent: i,
      targetContainers: [n]
    }, e !== null && (e = tn(e), e !== null && Jm(e)), t) : (t.eventSystemFlags |= a, e = t.targetContainers, n !== null && e.indexOf(n) === -1 && e.push(n), t);
  }
  function Uy(t, e, l, a, n) {
    switch (e) {
      case "focusin":
        return ya = Xi(
          ya,
          t,
          e,
          l,
          a,
          n
        ), !0;
      case "dragenter":
        return pa = Xi(
          pa,
          t,
          e,
          l,
          a,
          n
        ), !0;
      case "mouseover":
        return Sa = Xi(
          Sa,
          t,
          e,
          l,
          a,
          n
        ), !0;
      case "pointerover":
        var i = n.pointerId;
        return Vi.set(
          i,
          Xi(
            Vi.get(i) || null,
            t,
            e,
            l,
            a,
            n
          )
        ), !0;
      case "gotpointercapture":
        return i = n.pointerId, Qi.set(
          i,
          Xi(
            Qi.get(i) || null,
            t,
            e,
            l,
            a,
            n
          )
        ), !0;
    }
    return !1;
  }
  function Fm(t) {
    var e = Oa(t.target);
    if (e !== null) {
      var l = m(e);
      if (l !== null) {
        if (e = l.tag, e === 13) {
          if (e = g(l), e !== null) {
            t.blockedOn = e, Vr(t.priority, function() {
              km(l);
            });
            return;
          }
        } else if (e === 31) {
          if (e = _(l), e !== null) {
            t.blockedOn = e, Vr(t.priority, function() {
              km(l);
            });
            return;
          }
        } else if (e === 3 && l.stateNode.current.memoizedState.isDehydrated) {
          t.blockedOn = l.tag === 3 ? l.stateNode.containerInfo : null;
          return;
        }
      }
    }
    t.blockedOn = null;
  }
  function xs(t) {
    if (t.blockedOn !== null) return !1;
    for (var e = t.targetContainers; 0 < e.length; ) {
      var l = cr(t.nativeEvent);
      if (l === null) {
        l = t.nativeEvent;
        var a = new l.constructor(
          l.type,
          l
        );
        Zs = a, l.target.dispatchEvent(a), Zs = null;
      } else
        return e = tn(l), e !== null && Jm(e), t.blockedOn = l, !1;
      e.shift();
    }
    return !0;
  }
  function $m(t, e, l) {
    xs(t) && l.delete(e);
  }
  function Hy() {
    rr = !1, ya !== null && xs(ya) && (ya = null), pa !== null && xs(pa) && (pa = null), Sa !== null && xs(Sa) && (Sa = null), Vi.forEach($m), Qi.forEach($m);
  }
  function zs(t, e) {
    t.blockedOn === e && (t.blockedOn = null, rr || (rr = !0, o.unstable_scheduleCallback(
      o.unstable_NormalPriority,
      Hy
    )));
  }
  var Ts = null;
  function Pm(t) {
    Ts !== t && (Ts = t, o.unstable_scheduleCallback(
      o.unstable_NormalPriority,
      function() {
        Ts === t && (Ts = null);
        for (var e = 0; e < t.length; e += 3) {
          var l = t[e], a = t[e + 1], n = t[e + 2];
          if (typeof a != "function") {
            if (or(a || l) === null)
              continue;
            break;
          }
          var i = tn(l);
          i !== null && (t.splice(e, 3), e -= 3, Xc(
            i,
            {
              pending: !0,
              data: n,
              method: l.method,
              action: a
            },
            a,
            n
          ));
        }
      }
    ));
  }
  function Vn(t) {
    function e(v) {
      return zs(v, t);
    }
    ya !== null && zs(ya, t), pa !== null && zs(pa, t), Sa !== null && zs(Sa, t), Vi.forEach(e), Qi.forEach(e);
    for (var l = 0; l < ba.length; l++) {
      var a = ba[l];
      a.blockedOn === t && (a.blockedOn = null);
    }
    for (; 0 < ba.length && (l = ba[0], l.blockedOn === null); )
      Fm(l), l.blockedOn === null && ba.shift();
    if (l = (t.ownerDocument || t).$$reactFormReplay, l != null)
      for (a = 0; a < l.length; a += 3) {
        var n = l[a], i = l[a + 1], c = n[xe] || null;
        if (typeof i == "function")
          c || Pm(l);
        else if (c) {
          var r = null;
          if (i && i.hasAttribute("formAction")) {
            if (n = i, c = i[xe] || null)
              r = c.formAction;
            else if (or(n) !== null) continue;
          } else r = c.action;
          typeof r == "function" ? l[a + 1] = r : (l.splice(a, 3), a -= 3), Pm(l);
        }
      }
  }
  function tg() {
    function t(i) {
      i.canIntercept && i.info === "react-transition" && i.intercept({
        handler: function() {
          return new Promise(function(c) {
            return n = c;
          });
        },
        focusReset: "manual",
        scroll: "manual"
      });
    }
    function e() {
      n !== null && (n(), n = null), a || setTimeout(l, 20);
    }
    function l() {
      if (!a && !navigation.transition) {
        var i = navigation.currentEntry;
        i && i.url != null && navigation.navigate(i.url, {
          state: i.getState(),
          info: "react-transition",
          history: "replace"
        });
      }
    }
    if (typeof navigation == "object") {
      var a = !1, n = null;
      return navigation.addEventListener("navigate", t), navigation.addEventListener("navigatesuccess", e), navigation.addEventListener("navigateerror", e), setTimeout(l, 100), function() {
        a = !0, navigation.removeEventListener("navigate", t), navigation.removeEventListener("navigatesuccess", e), navigation.removeEventListener("navigateerror", e), n !== null && (n(), n = null);
      };
    }
  }
  function fr(t) {
    this._internalRoot = t;
  }
  Os.prototype.render = fr.prototype.render = function(t) {
    var e = this._internalRoot;
    if (e === null) throw Error(u(409));
    var l = e.current, a = qe();
    Zm(l, a, t, e, null, null);
  }, Os.prototype.unmount = fr.prototype.unmount = function() {
    var t = this._internalRoot;
    if (t !== null) {
      this._internalRoot = null;
      var e = t.containerInfo;
      Zm(t.current, 2, null, t, null, null), rs(), e[Pa] = null;
    }
  };
  function Os(t) {
    this._internalRoot = t;
  }
  Os.prototype.unstable_scheduleHydration = function(t) {
    if (t) {
      var e = Yr();
      t = { blockedOn: null, target: t, priority: e };
      for (var l = 0; l < ba.length && e !== 0 && e < ba[l].priority; l++) ;
      ba.splice(l, 0, t), l === 0 && Fm(t);
    }
  };
  var eg = h.version;
  if (eg !== "19.3.1")
    throw Error(
      u(
        527,
        eg,
        "19.3.1"
      )
    );
  dt.findDOMNode = function(t) {
    var e = t._reactInternals;
    if (e === void 0)
      throw typeof t.render == "function" ? Error(u(188)) : (t = Object.keys(t).join(","), Error(u(268, t)));
    return t = R(e), t = t !== null ? N(t) : null, t = t === null ? null : t.stateNode, t;
  };
  var wy = {
    bundleType: 0,
    version: "19.3.1",
    rendererPackageName: "react-dom",
    currentDispatcherRef: et,
    reconcilerVersion: "19.3.1"
  };
  if (typeof __REACT_DEVTOOLS_GLOBAL_HOOK__ < "u") {
    var Ns = __REACT_DEVTOOLS_GLOBAL_HOOK__;
    if (!Ns.isDisabled && Ns.supportsFiber)
      try {
        Nl = Ns.inject(
          wy
        ), se = Ns;
      } catch {
      }
  }
  return Ki.createRoot = function(t, e) {
    if (!d(t)) throw Error(u(299));
    var l = !1, a = "", n = Xd, i = Zd, c = Kd;
    return e != null && (e.unstable_strictMode === !0 && (l = !0), e.identifierPrefix !== void 0 && (a = e.identifierPrefix), e.onUncaughtError !== void 0 && (n = e.onUncaughtError), e.onCaughtError !== void 0 && (i = e.onCaughtError), e.onRecoverableError !== void 0 && (c = e.onRecoverableError)), e = Qm(
      t,
      1,
      !1,
      null,
      null,
      l,
      a,
      null,
      n,
      i,
      c,
      tg
    ), t[Pa] = e.current, Yo(t), new fr(e);
  }, Ki.hydrateRoot = function(t, e, l) {
    if (!d(t)) throw Error(u(299));
    var a = !1, n = "", i = Xd, c = Zd, r = Kd, v = null;
    return l != null && (l.unstable_strictMode === !0 && (a = !0), l.identifierPrefix !== void 0 && (n = l.identifierPrefix), l.onUncaughtError !== void 0 && (i = l.onUncaughtError), l.onCaughtError !== void 0 && (c = l.onCaughtError), l.onRecoverableError !== void 0 && (r = l.onRecoverableError), l.formState !== void 0 && (v = l.formState)), e = Qm(
      t,
      1,
      !0,
      e,
      l ?? null,
      a,
      n,
      v,
      i,
      c,
      r,
      tg
    ), e.context = Xm(null), l = e.current, a = qe(), a = Ls(a), n = na(a), n.callback = null, ia(l, n, a), l = a, e.current.lanes = l, fl(e, l), El(e), t[Pa] = e.current, Yo(t), new Os(e);
  }, Ki.version = "19.3.1", Ki;
}
var fg;
function Ky() {
  if (fg) return hr.exports;
  fg = 1;
  function o() {
    if (!(typeof __REACT_DEVTOOLS_GLOBAL_HOOK__ > "u" || typeof __REACT_DEVTOOLS_GLOBAL_HOOK__.checkDCE != "function"))
      try {
        __REACT_DEVTOOLS_GLOBAL_HOOK__.checkDCE(o);
      } catch (h) {
        console.error(h);
      }
  }
  return o(), hr.exports = Zy(), hr.exports;
}
var Jy = Ky(), K = Dr();
const pr = /* @__PURE__ */ By(K);
var ky = Dg();
function Qn(o) {
  return typeof o == "object" ? o.key : o;
}
function dg(o, h, s) {
  const u = o.length;
  return new Proxy(o, {
    get(d, m, g) {
      if (typeof m == "string") {
        const _ = m.charCodeAt(0);
        if (_ >= 48 && _ <= 57) {
          const T = +m;
          if (Number.isInteger(T) && T >= 0 && T < u) {
            let R = d[T];
            if (typeof R != "object") {
              const N = h[T * 2];
              R = d[T] = {
                index: T,
                key: R,
                start: N,
                size: h[T * 2 + 1],
                end: N + h[T * 2 + 1],
                lane: 0
              }, s.push(T);
            }
            return R;
          }
        }
        if (m === "length") return u;
      }
      return Reflect.get(d, m, g);
    }
  });
}
function Xn(o, h, s) {
  let u = s.initialDeps ?? [], d, m = !0;
  function g() {
    const _ = o();
    return (_.length !== u.length || _.some((R, N) => u[N] !== R)) && (u = _, d = h(..._), s != null && s.onChange && !(m && s.skipInitialOnChange) && s.onChange(d), m = !1), d;
  }
  return g.updateDeps = (_) => {
    u = _;
  }, g;
}
function hg(o, h) {
  if (o === void 0)
    throw new Error("Unexpected undefined");
  return o;
}
const xl = (o, h) => Math.abs(o - h) < 1.01, Iy = (o, h, s) => {
  let u;
  return Object.assign(
    function(...d) {
      o.clearTimeout(u), u = o.setTimeout(() => h.apply(this, d), s);
    },
    {
      // The handle is closure-local, so a caller that has already
      // unsubscribed has no way to stop a queued call. Teardown paths use
      // this to drop the pending invocation instead of letting it land.
      cancel: () => {
        o.clearTimeout(u);
      }
    }
  );
};
function Wy({
  offset: o,
  isScrolling: h,
  elementMax: s,
  holdOffset: u,
  scrollOffset: d,
  pendingWrite: m,
  clampedMaxAtWrite: g,
  ownWriteAt: _
}) {
  var T;
  return h && m === null && o === d ? "spurious" : m !== null && Math.abs(o - m.target) < 1.5 ? "readBack" : m !== null && !m.smooth && s !== null && m.target > s + u + 0.5 && Math.abs(o - (s + u)) < 1.5 || m !== null && !m.smooth && ((T = m.lowMaxes) != null && T.some((R) => Math.abs(o - R) < 1.5)) ? "clampedReadBack" : g !== null && Math.abs(o - g) < 1.5 ? "clampedEcho" : !h && _ !== null && Math.abs(o - _) < 1.5 ? "restEcho" : "external";
}
const Fy = (o) => o === "smooth" || o === "smoothFinishing";
function $y({
  kind: o,
  offset: h,
  command: s,
  target: u,
  prevOffset: d,
  maxOffset: m
}) {
  let g;
  const _ = () => g ?? (g = u());
  return o !== "spurious" && o !== "readBack" && // Our own write, clamped (`clampedReadBack`, #1310): the command is not
  // retired by it, and reconcile retargets below the new max.
  o !== "clampedReadBack" && (s == null ? void 0 : s.index) != null && // Nothing has been written for a command waiting for the tail; these
  // are the fling's events.
  s.phase !== "queued" && // A non-smooth write lands at once, so any other scroll event is the
  // user's, even before reconcile saw the target reached (the target may
  // keep moving, or iOS ignored the write under a finger). A write the
  // browser clamped because the sizer hasn't grown yet reads back at the
  // max, which is also where the fresh target clamps, so the check below
  // keeps it reconciling (#1294). While a smooth scroll's animation may
  // still report, its events look like a user's, so it yields only once it
  // has landed.
  !Fy(s.phase) && !xl(h, s.lastTargetOffset) && !xl(h, _()) && // The max dropped below where the element was (our last write, or a
  // compensation write since) and the browser clamped it there. The fresh
  // target moved too (an `auto` target that now fits switches edges), so
  // reconcile writes it.
  !(d > h && !xl(d, h) && xl(h, m())) && // Our own write reported again at rest (`restEcho`): nothing else has
  // moved the element. Once the target has moved since the command wrote
  // it, reconcile lands the command there (with `scrollend`, a correction's
  // echo arrives before reconcile has run on the measurements behind it).
  // While it has not, reconcile brings the element back only on a frame
  // before this echo; with `scrollend` there is none, and the command ends
  // here.
  (o !== "restEcho" || _() === s.lastTargetOffset) && // A compensation write's clamped echo (#1258) keeps the command. The
  // order is deliberate, not tidiness: this clause stays after `target()`
  // (and `clampedReadBack` before it) because `target()` can rebuild the
  // measurements, so it must run for exactly the events it always did.
  o !== "clampedEcho";
}
const zr = 40;
function Py(o) {
  const h = o[o.length - 1];
  if (h === void 0) return !1;
  let s = o.length - 2;
  for (; s >= 0 && h.t - o[s].t < zr; ) s--;
  if (s < 0) return !1;
  const u = o[s];
  let d = s - 1;
  for (; d >= 0 && u.t - o[d].t < zr; ) d--;
  if (d < 0) return !1;
  const m = o[d], g = (h.offset - u.offset) / (h.t - u.t), _ = (u.offset - m.offset) / (u.t - m.t);
  return g * _ >= 0 && Math.abs(g) >= 2 * Math.abs(_) && Math.abs(g) - Math.abs(_) >= 0.8;
}
function t1(o) {
  const h = o[o.length - 1];
  if (h === void 0) return !1;
  let s = o.length - 2;
  for (; s >= 0 && h.t - o[s].t < zr; ) s--;
  if (s < 0) return !1;
  const u = o[s];
  return Math.abs(h.offset - u.offset) / (h.t - u.t) >= 0.05;
}
let Ji;
const Cs = () => {
  if (Ji !== void 0) return Ji;
  if (typeof navigator > "u") return Ji = !1;
  if (/iP(hone|od|ad)/.test(navigator.userAgent)) return Ji = !0;
  const o = navigator.maxTouchPoints;
  return Ji = navigator.platform === "MacIntel" && o !== void 0 && o > 0;
};
let Sr;
const e1 = () => Sr !== void 0 ? Sr : Sr = Cs() && typeof CSS < "u" && typeof CSS.supports == "function" && CSS.supports("overflow-anchor: auto"), l1 = () => !Cs() || e1();
let js;
const a1 = () => {
  if (js !== void 0) return js;
  if (typeof navigator > "u") return js = !1;
  const o = navigator.userAgent;
  return js = /AppleWebKit/.test(o) && !/Chrome|Chromium|Android|jsdom|HappyDOM/.test(o);
}, Zn = {
  capture: !0,
  passive: !0
};
class n1 {
  constructor(h) {
    this.host = h, this._touch = null, this.inMotion = () => this._touch !== null && this._touch.phase !== "lateFling", this.dragging = () => {
      var s;
      return ((s = this._touch) == null ? void 0 : s.phase) === "down" && this._touch.moved;
    }, this.tail = () => {
      var s;
      return ((s = this._touch) == null ? void 0 : s.phase) === "tail" ? this._touch.moved ? "fling" : "tap" : null;
    }, this.onScroll = ({
      isScrolling: s,
      ownReadBack: u,
      moved: d,
      external: m
    }) => {
      var g, _, T;
      return s && ((g = this._touch) == null ? void 0 : g.phase) === "tail" ? this._openTail(this._touch.moved || !u, !1) : ((_ = this._touch) == null ? void 0 : _.phase) === "lateFling" && (this.host.now() > this._touch.until ? this._touch = null : m && s && d && this._openTail(!0, !1)), !u && s && d && ((T = this._touch) == null ? void 0 : T.phase) === "down" ? (this._touch.moved = !0, !0) : !1;
    }, this.touchStart = () => {
      this.end(), this._touch = { phase: "down", moved: !1 };
    }, this.touchEnd = () => {
      var s;
      const u = ((s = this._touch) == null ? void 0 : s.phase) === "down" && this._touch.moved;
      this.end(), this._openTail(u, u);
    }, this.end = () => {
      var s;
      const u = this.host.getWindow();
      ((s = this._touch) == null ? void 0 : s.phase) === "tail" && u != null && u.clearTimeout(this._touch.timerId), this._touch = null;
    }, this.listen = (s) => {
      const u = () => this.touchStart(), d = () => this.touchEnd();
      return s.addEventListener("touchstart", u, Zn), s.addEventListener("touchend", d, Zn), s.addEventListener("touchcancel", d, Zn), () => {
        s.removeEventListener(
          "touchstart",
          u,
          Zn
        ), s.removeEventListener("touchend", d, Zn), s.removeEventListener(
          "touchcancel",
          d,
          Zn
        ), this.end();
      };
    }, this._openTail = (s, u) => {
      const d = this.host.getWindow();
      if (d == null) return;
      this.end();
      const m = {
        phase: "tail",
        moved: s,
        awaitingFling: u,
        // Only fires while this tail is current: `end` clears it otherwise.
        timerId: d.setTimeout(() => {
          if (this.host.tailStillMoving()) {
            this._openTail(m.moved, m.awaitingFling);
            return;
          }
          this._touch = m.awaitingFling ? { phase: "lateFling", until: this.host.now() + 1e3 } : null, this.host.onTailClosed();
        }, 150)
      };
      this._touch = m;
    };
  }
  get touch() {
    return this._touch;
  }
}
const mg = (o) => {
  const { clientWidth: h, clientHeight: s } = o;
  return { width: h, height: s };
}, Rg = (o) => {
  const h = /* @__PURE__ */ new Set();
  return {
    schedule: (s) => {
      const u = o.requestAnimationFrame(() => {
        h.delete(u), s();
      });
      h.add(u);
    },
    cancel: () => {
      h.forEach((s) => o.cancelAnimationFrame(s)), h.clear();
    }
  };
}, i1 = (o) => o, u1 = (o) => {
  const h = o.overscan * Math.max(o.lanes ?? 1, 1), s = Math.max(o.startIndex - h, 0), d = Math.min(o.endIndex + h, o.count - 1) - s + 1, m = new Array(d);
  for (let g = 0; g < d; g++)
    m[g] = s + g;
  return m;
}, s1 = (o, h) => {
  const s = o.scrollElement;
  if (!s)
    return;
  const u = o.targetWindow;
  if (!u)
    return;
  const d = (_) => {
    const { width: T, height: R } = _;
    h({ width: Math.round(T), height: Math.round(R) });
  };
  if (d(mg(s)), !u.ResizeObserver)
    return () => {
    };
  const m = Rg(u), g = new u.ResizeObserver(() => {
    const _ = () => {
      d(mg(s));
    };
    o.options.useAnimationFrameWithResizeObserver ? m.schedule(_) : _();
  });
  return g.observe(s, { box: "content-box" }), () => {
    g.unobserve(s), m.cancel();
  };
}, Tr = {
  passive: !0
}, c1 = typeof window > "u" ? !0 : "onscrollend" in window, o1 = (o, h, s) => {
  const u = o.scrollElement;
  if (!u)
    return;
  const d = o.targetWindow;
  if (!d)
    return;
  const m = o.options.useScrollendEvent && c1;
  let g = 0;
  const _ = m ? null : Iy(
    d,
    () => h(s(u), !1),
    o.options.isScrollingResetDelay
  ), T = (p) => () => {
    g = s(u), _ == null || _(), h(g, p);
  }, R = T(!0), N = T(!1);
  return u.addEventListener("scroll", R, Tr), m && u.addEventListener("scrollend", N, Tr), () => {
    u.removeEventListener("scroll", R), m && u.removeEventListener("scrollend", N), _ == null || _.cancel();
  };
}, r1 = (o, h) => o1(o, h, (s) => {
  const { horizontal: u, isRtl: d } = o.options;
  return u ? s.scrollLeft * (d && -1 || 1) : s.scrollTop;
}), f1 = (o, h, s) => {
  if (s.options.useCachedMeasurements) {
    const u = s.indexFromElement(o), d = s.options.getItemKey(u);
    return s.itemSizeCache.get(d) ?? s.options.estimateSize(u);
  }
  if (h != null && h.borderBoxSize) {
    const u = h.borderBoxSize[0];
    if (u)
      return Math.round(
        u[s.options.horizontal ? "inlineSize" : "blockSize"]
      );
  }
  if (!h) {
    const u = s.indexFromElement(o), d = s.options.getItemKey(u), m = s.itemSizeCache.get(d);
    if (m !== void 0)
      return m;
  }
  return o[s.options.horizontal ? "offsetWidth" : "offsetHeight"];
}, d1 = (o, {
  adjustments: h = 0,
  behavior: s
}, u) => {
  var d;
  const { scrollElement: m, options: g } = u, _ = o + h, T = g.horizontal && g.isRtl;
  (d = m == null ? void 0 : m.scrollTo) == null || d.call(m, {
    [g.horizontal ? "left" : "top"]: T ? -_ : _,
    behavior: s
  });
}, h1 = d1, gg = (o, h) => o === "smooth" ? h ? "smoothLanded" : "smooth" : "instant", ki = (o) => (o == null ? void 0 : o.phase) === "smooth" || (o == null ? void 0 : o.phase) === "smoothLanded";
function m1(o, h, s, u) {
  if (h === 0) return !1;
  const d = u(0), m = /* @__PURE__ */ new Set();
  let g = 0;
  for (; g < o; ) {
    const T = s(g);
    if (T === d) break;
    m.add(T), g++;
  }
  const _ = o - g;
  if (_ === 0 || _ >= h) return !1;
  for (let T = 0; T < _; T++)
    if (u(T) !== s(g + T)) return !1;
  for (let T = _; T < h; T++)
    if (m.has(u(T))) return !1;
  return !0;
}
class g1 {
  constructor(h) {
    this.unsubs = [], this._ownInitialOffset = !1, this._detachedFrom = null, this._lastSeenOffset = null, this.scrollElement = null, this.targetWindow = null, this.isScrolling = !1, this._scrollState = null, this.measurementsCache = [], this._singleLaneMeasurements = null, this.itemSizeCache = /* @__PURE__ */ new Map(), this.elementKeys = /* @__PURE__ */ new WeakMap(), this.itemSizeCacheVersion = 0, this.builtMeasurementOptions = null, this.builtItemSizeCacheVersion = -1, this.pendingResizes = [], this.laneAssignments = /* @__PURE__ */ new Map(), this.laneLastIndex = [], this.pendingMin = null, this.prevLanes = void 0, this.lanesChangedFlag = !1, this.lanesSettling = !1, this.initialMeasurementsCacheApplied = !1, this.pendingScrollAnchor = null, this.scrollRect = null, this.scrollOffset = null, this.scrollDirection = null, this._holdOffset = 0, this._wheelTimer = null, this._edgeFlushFrame = null, this._reportedOverscroll = !1, this._trailing = 0, this._drawnListEnd = 1 / 0, this._iosGesture = new n1({
      getWindow: () => this.targetWindow,
      now: () => this.now(),
      // The end of a fling can move less than a pixel per scroll event, so
      // events can stop for 150ms while the fling is still running (seen on
      // an iPhone, 27.0.1). A command waiting for it would then be written
      // into the fling and overridden. The element having moved since the
      // last event means it has not ended: wait again. Not while our own
      // write has yet to report: that moved it.
      tailStillMoving: () => {
        const s = this.scrollState;
        if ((s == null ? void 0 : s.phase) !== "queued" || this.pendingWrite !== null)
          return !1;
        const u = this._readElementOffset();
        return u === null || this._lastElementOffset === null || Math.abs(u - this._lastElementOffset) < 1 ? !1 : (this._lastElementOffset = u, s.samples = [...s.samples ?? [], { t: this.now(), offset: u }], !0);
      },
      onTailClosed: () => {
        const s = this.scrollState;
        (s == null ? void 0 : s.phase) === "queued" && t1(s.samples ?? []) && (this.scrollState = null), this._flushHoldIfReady(!0), this._writeAwaitingCommand(), this._retryClampedAdjustment();
      }
    }), this._lastElementOffset = null, this.pendingWrite = null, this._ownWriteAt = null, this._clampedAdjustment = null, this.elementsCache = /* @__PURE__ */ new Map(), this._resizeBatch = null, this._dropQueued = !1, this._remountedNodes = /* @__PURE__ */ new WeakSet(), this._measuringRemount = !1, this.now = () => {
      var s, u, d;
      return ((d = (u = (s = this.targetWindow) == null ? void 0 : s.performance) == null ? void 0 : u.now) == null ? void 0 : d.call(u)) ?? Date.now();
    }, this.observer = /* @__PURE__ */ (() => {
      let s = null, u = null, d = !1, m = !1;
      const g = /* @__PURE__ */ new Set(), _ = () => {
        if (s)
          return s;
        const R = this.targetWindow;
        if (!R || !R.ResizeObserver)
          return null;
        const N = u = Rg(R);
        return s = new R.ResizeObserver((p) => {
          const A = () => {
            const L = { sync: !1 };
            this._resizeBatch = L;
            try {
              p.forEach(T);
            } finally {
              this._resizeBatch = null, L.notify && (this.notify(L.sync), this._noteClampMax(), this._flushHoldIfReady(!0), this._retryClampedAdjustment(), this.measureElement(null));
            }
          };
          if (this.options.useAnimationFrameWithResizeObserver)
            N.schedule(A);
          else {
            d = !0;
            try {
              A();
            } finally {
              d = !1;
            }
          }
        });
      }, T = (R) => {
        const N = R.target, p = this.indexFromElement(N);
        if (!N.isConnected) {
          this.observer.unobserve(N);
          const A = this.elementKeys.get(N);
          A !== void 0 && this.elementsCache.get(A) === N && this.elementsCache.delete(A);
          return;
        }
        if (this.isIndexInRange(p) && this.shouldMeasureDuringScroll(p)) {
          this._measuringRemount = this._remountedNodes.delete(N);
          try {
            this.resizeItem(p, this.options.measureElement(N, R, this));
          } finally {
            this._measuringRemount = !1;
          }
        }
      };
      return {
        disconnect: () => {
          var R;
          (R = _()) == null || R.disconnect(), u == null || u.cancel(), g.clear(), m = !1, s = null, u = null;
        },
        observe: (R) => {
          const N = _();
          if (N) {
            if (!d) {
              N.observe(R, { box: "border-box" });
              return;
            }
            g.add(R), m || (m = !0, u == null || u.schedule(() => {
              m = !1, g.forEach((p) => {
                p.isConnected && (s == null || s.observe(p, { box: "border-box" }));
              }), g.clear();
            }));
          }
        },
        unobserve: (R) => {
          var N;
          g.delete(R), (N = _()) == null || N.unobserve(R);
        },
        isDelivering: () => d,
        asDelivery: (R) => {
          const N = d;
          d = !0;
          try {
            R();
          } finally {
            d = N;
          }
        }
      };
    })(), this.range = null, this.setOptions = (s) => {
      var u, d;
      const m = {
        debug: !1,
        initialOffset: 0,
        overscan: 1,
        paddingStart: 0,
        paddingEnd: 0,
        scrollPaddingStart: 0,
        scrollPaddingEnd: 0,
        horizontal: !1,
        getItemKey: i1,
        rangeExtractor: u1,
        onChange: () => {
        },
        measureElement: f1,
        initialRect: { width: 0, height: 0 },
        scrollMargin: 0,
        gap: 0,
        indexAttribute: "data-index",
        initialMeasurementsCache: [],
        lanes: 1,
        anchorTo: "start",
        followOnAppend: !1,
        scrollEndThreshold: 1,
        isScrollingResetDelay: 150,
        enabled: !0,
        isRtl: !1,
        useScrollendEvent: !1,
        useAnimationFrameWithResizeObserver: !1,
        laneAssignmentMode: "estimate",
        useCachedMeasurements: !1
      };
      for (const p in s) {
        const A = s[p];
        A !== void 0 && (m[p] = A);
      }
      this._ownInitialOffset = s.initialOffset !== void 0;
      const g = this.options;
      let _ = null, T = null, R = !1;
      if (g !== void 0 && g.enabled && m.enabled && m.anchorTo === "end" && this.scrollElement !== null) {
        const p = g.count, A = m.count, L = g.lanes === 1 && this.canShiftFromPendingResizes(), B = L ? this.measurementsCache : this.getMeasurements(), q = ((u = this._singleLaneMeasurements) == null ? void 0 : u.items) ?? B, U = (Z) => Qn(q[Z]), J = p > 0 ? U(0) : null, j = p > 0 ? U(p - 1) : null, D = A !== p || p > 0 && A > 0 && (m.getItemKey(0) !== J || m.getItemKey(A - 1) !== j), V = m.paddingStart !== g.paddingStart, it = m.getItemKey !== g.getItemKey && m.scrollMargin === g.scrollMargin && this.scrollState === null && this.pendingScrollAnchor === null && this._clampedAdjustment === null;
        if (D || V || it) {
          R = D;
          let Z = p > 0 ? L ? this.pendingItemForOffset(this.getScrollOffset()) : this.getVirtualItemForOffset(this.getScrollOffset()) ?? B[0] : null;
          for (; Z && !L && B[Z.index].size === 0 && ((d = B[Z.index + 1]) == null ? void 0 : d.start) === Z.start; )
            Z = B[Z.index + 1];
          Z && (_ = [
            Z.key,
            this.getScrollOffset() - Z.start,
            Z.start,
            Z.index
          ]);
          const at = m.followOnAppend === !0 ? "auto" : m.followOnAppend || null;
          at && A > 0 && // The key check first: `isAtEnd` reads the element's layout, and
          // a new `getItemKey` brings every render here.
          (p === 0 || m.getItemKey(A - 1) !== j) && this.isAtEnd(g.scrollEndThreshold) && (A > p || m1(
            p,
            A,
            U,
            m.getItemKey
          )) && (T = at);
        }
      }
      this.options = m, R && (this.pendingMin = 0, this.itemSizeCacheVersion++);
      let N = null;
      if (_ && this.scrollOffset !== null && !this._awaitingCommandReadBack()) {
        const [p, A, L, B] = _, q = this.getMeasurements(), { count: U, getItemKey: J } = this.options;
        let j = B < U && J(B) === p ? B : 0;
        for (; j < U && J(j) !== p; )
          j++;
        if (j < U) {
          const F = q[j];
          if (F && (R || Math.abs(F.start - L) > 0.01)) {
            const D = Math.max(0, F.start + A);
            !T && D !== this.scrollOffset && (N = D - this.scrollOffset, this.scrollOffset = D);
          }
        }
      }
      T ? this.pendingScrollAnchor = { kind: "follow", behavior: T } : N !== null && (this._canWriteScroll() ? this.pendingScrollAnchor = { kind: "anchor", delta: N } : (this._holdOffset += N, this._followAnchor(N)));
    }, this.notify = (s) => {
      var u, d;
      (d = (u = this.options).onChange) == null || d.call(u, this, s);
    }, this.maybeNotify = Xn(
      () => (this.calculateRange(), [
        this.isScrolling,
        this.range ? this.range.startIndex : null,
        this.range ? this.range.endIndex : null
      ]),
      (s) => {
        this.notify(s);
      },
      {
        key: !1,
        debug: () => this.options.debug,
        initialDeps: [
          this.isScrolling,
          this.range ? this.range.startIndex : null,
          this.range ? this.range.endIndex : null
        ]
      }
    ), this.cleanup = () => {
      var s;
      this.unsubs.filter(Boolean).forEach((u) => u()), this.unsubs = [], this.scrollState = null, this.observer.disconnect(), this.rafId != null && this.targetWindow && (this.targetWindow.cancelAnimationFrame(this.rafId), this.rafId = null), (s = this._momentumStop) == null || s.restore(), this._momentumStop = null, this.isScrolling = !1, this.scrollDirection = null, this._holdOffset = 0, this.targetWindow && (this._wheelTimer !== null && this.targetWindow.clearTimeout(this._wheelTimer), this._edgeFlushFrame !== null && this.targetWindow.cancelAnimationFrame(this._edgeFlushFrame)), this._wheelTimer = null, this._edgeFlushFrame = null, this._reportedOverscroll = !1, this._trailing = 0, this._clampedAdjustment = null, this.pendingWrite = null, this._ownWriteAt = null, this.scrollElement !== null && (this._detachedFrom = this.scrollElement), this.scrollElement = null, this.targetWindow = null;
    }, this._didMount = () => () => {
      this.cleanup();
    }, this._willUpdate = () => {
      var s;
      const u = this.options.enabled ? this.options.getScrollElement() : null;
      if (this.scrollElement !== u) {
        if (this.cleanup(), !u) {
          this.maybeNotify();
          return;
        }
        if (this.scrollElement = u, this.scrollElement && "ownerDocument" in this.scrollElement ? this.targetWindow = this.scrollElement.ownerDocument.defaultView : this.targetWindow = ((s = this.scrollElement) == null ? void 0 : s.window) ?? null, this._ownInitialOffset) {
          if (u === this._detachedFrom && this.scrollOffset !== null) {
            const g = this._readElementOffset();
            g !== null && this._lastSeenOffset !== null && Math.abs(g - this._lastSeenOffset) > 1 && (this.scrollOffset = g);
          }
        } else {
          const g = this._readElementOffset();
          g !== null && (this.scrollOffset = g);
        }
        this._detachedFrom = null, this.elementsCache.forEach((g) => {
          this.observer.observe(g);
        });
        let m = !1;
        if (this.unsubs.push(
          this.options.observeElementRect(this, (g) => {
            this.options.useCachedMeasurements || (this.scrollRect = g, this.maybeNotify(), m && this.measureElement(null));
          })
        ), m = !0, this.unsubs.push(
          this.options.observeElementOffset(this, (g, _) => {
            var T, R, N, p;
            const A = _ ? this._elementMaxScrollOffset() : null;
            this._readTrailing(A);
            const L = this._reportedOverscroll;
            this._reportedOverscroll = g < 0 || A !== null && g > A + 1;
            const B = g;
            this._lastElementOffset = B, this._lastSeenOffset = B, g = this._toLayoutOffset(g);
            const q = this._classifyScrollEvent(
              g,
              _,
              A
            );
            if (q === "spurious") return;
            q === "readBack" ? g = this.pendingWrite.target : q === "clampedReadBack" && ((T = this.scrollState) == null ? void 0 : T.index) != null && // Not `elementMax`: an adapter can report the read-back at rest.
            g < this.getMaxScrollOffset() - 1.5 ? this.scrollState.lastTargetOffset = g : $y({
              kind: q,
              offset: g,
              command: this.scrollState,
              target: () => this.getScrollStateTarget(this.scrollState),
              prevOffset: this.getScrollOffset(),
              maxOffset: () => this.getMaxScrollOffset()
            }) && (this.scrollState = null), this.pendingWrite = null, q === "readBack" || q === "clampedReadBack" || q === "clampedEcho" ? this._ownWriteAt = g : q !== "restEcho" && (this._ownWriteAt = null), this._clampedAdjustment !== null && Math.abs(g - this._clampedAdjustment.maxAtWrite) >= 1.5 && (this._clampedAdjustment = null);
            const U = this.getScrollOffset(), J = this.scrollDirection;
            this.scrollDirection = _ ? U === g ? this.scrollDirection : U < g ? "forward" : "backward" : null, this.scrollOffset = g, this.isScrolling = _;
            const j = this.scrollState;
            if ((j == null ? void 0 : j.phase) === "queued" && q === "external" && _)
              if (L || this._reportedOverscroll)
                j.samples = [];
              else {
                const F = this.now();
                j.samples = [
                  ...(j.samples ?? []).filter(
                    (D) => F - D.t <= 200
                  ),
                  { t: F, offset: B }
                ], (J !== null && this.scrollDirection !== J || Py(j.samples)) && (this.scrollState = null);
              }
            this._iosGesture.onScroll({
              isScrolling: _,
              ownReadBack: q === "readBack",
              moved: g !== U,
              // Neither our write's read-back nor a frame of our smooth
              // animation: the user or a fling moved it.
              external: q === "external" && ((R = this.scrollState) == null ? void 0 : R.phase) !== "smooth" && ((N = this.scrollState) == null ? void 0 : N.phase) !== "smoothFinishing"
            }) && // The user scrolls: a command still waiting for the tail is
            // theirs to override, like a written one would be.
            ((p = this.scrollState) == null ? void 0 : p.phase) === "queued" && (this.scrollState = null), this._flushHoldIfReady(!0), this._flushHoldAtTop(), this.scrollState && this.scheduleScrollReconcile(), this.maybeNotify();
          })
        ), "addEventListener" in this.scrollElement) {
          const g = this.scrollElement;
          if (this.unsubs.push(this._iosGesture.listen(g)), a1()) {
            const _ = () => {
              const T = this.targetWindow;
              T !== null && (this._wheelTimer !== null && T.clearTimeout(this._wheelTimer), this._wheelTimer = T.setTimeout(() => {
                this._wheelTimer = null, this._flushHoldIfReady(!0), this._retryClampedAdjustment();
              }, 150), this._flushHoldAtTop());
            };
            g.addEventListener("wheel", _, Tr), this.unsubs.push(() => g.removeEventListener("wheel", _));
          }
        }
        this._scrollToOffset(this.getScrollOffset()), this._readTrailing(this._elementMaxScrollOffset()), this.maybeNotify();
      }
      this._noteClampMax();
      const d = this.pendingScrollAnchor;
      if (this.pendingScrollAnchor = null, d && this.scrollElement && this.options.enabled)
        if (d.kind === "anchor")
          this._clampedAdjustment = this._clampedBy(this.getScrollOffset()), this._canWriteScroll() ? ki(this.scrollState) && !this._landedBeforeAnchor(this.scrollState, d.delta) ? this._clampedAdjustment = null : (this._followAnchor(d.delta), this._scrollToOffset(this.getScrollOffset())) : (this._holdOffset += d.delta, this._followAnchor(d.delta), this.notify(!1));
        else {
          const m = this.scrollState, g = m != null && m.toEnd ? m.onSettled : void 0;
          m && g && (m.onSettled = void 0), this.scrollToEnd({ behavior: d.behavior, onSettled: g });
        }
      this._flushHoldIfReady(!1), this._retryClampedAdjustment(!0);
    }, this._classifyScrollEvent = (s, u, d) => {
      var m;
      return Wy({
        offset: s,
        isScrolling: u,
        elementMax: d,
        holdOffset: this._holdOffset,
        scrollOffset: this.scrollOffset,
        pendingWrite: this.pendingWrite,
        clampedMaxAtWrite: ((m = this._clampedAdjustment) == null ? void 0 : m.maxAtWrite) ?? null,
        ownWriteAt: this._ownWriteAt
      });
    }, this._retryClampedAdjustment = (s = !1) => {
      if (!this.scrollElement || !this.options.enabled || !this._canWriteScroll())
        return;
      const u = this._clampedAdjustment;
      if (u !== null) {
        const { target: m, maxAtWrite: g } = u, _ = this.getMaxScrollOffset();
        if (_ > g + 0.5) {
          this._clampedAdjustment = m > _ + 0.5 ? { target: m, maxAtWrite: _ } : null, this._scrollToOffset(m);
          return;
        }
      }
      const d = (u == null ? void 0 : u.target) ?? this.scrollOffset;
      if (s && d !== null && (u !== null || d > 0 && this._holdOffset === 0) && this._isUnscrollable()) {
        this._clampedAdjustment = null;
        const m = this.scrollOffset !== null && this.scrollOffset > 0;
        m && (this.scrollOffset = 0), this.pendingWrite !== null && xl(this.pendingWrite.target, d) && (this.pendingWrite.target = 0), this.scrollState !== null && this.scrollState.index == null && (this.scrollState.lastTargetOffset = 0), m && this.notify(!1);
      }
    }, this._writeAwaitingCommand = () => {
      const s = this.scrollState;
      if (s === null || s.phase !== "queued") return;
      const { behavior: u } = s;
      this.getMeasurements(), s.index != null && s.align === "auto" && (s.autoEdge = this.getAutoEdge(s.index));
      const d = this.getScrollStateTarget(s);
      s.lastTargetOffset = d, this._clampedAdjustment = null, s.phase = gg(
        u,
        s.index != null && xl(d, this.getScrollOffset())
      ), this._scrollToOffset(d, { behavior: u }), this.scheduleScrollReconcile();
    }, this._readElementOffset = () => {
      const s = this.scrollElement;
      if (s == null) return null;
      const { horizontal: u, isRtl: d } = this.options;
      return typeof s.scrollTop == "number" ? u ? s.scrollLeft * (d && -1 || 1) : s.scrollTop : typeof s.scrollY == "number" ? u ? s.scrollX * (d && -1 || 1) : s.scrollY : null;
    }, this._canWriteScroll = () => !(Cs() && this._iosGesture.inMotion()) && !this._reportedOverscroll && this._wheelTimer === null, this._holdAtTop = () => {
      if (this._holdOffset === 0) return !1;
      const s = this._readElementOffset();
      return s !== null && Math.min(s, s + this._holdOffset) < this.options.scrollMargin + 1;
    }, this._flushHoldAtTop = () => {
      const s = this.targetWindow;
      s === null || this._wheelTimer === null || this._edgeFlushFrame !== null || !this._holdAtTop() || (this._edgeFlushFrame = s.requestAnimationFrame(() => {
        this._edgeFlushFrame = s.requestAnimationFrame(() => {
          this._edgeFlushFrame = null, !(this._wheelTimer === null || !this._holdAtTop()) && (s.clearTimeout(this._wheelTimer), this._wheelTimer = null, this._flushHoldIfReady(!0), this._retryClampedAdjustment());
        });
      }));
    }, this._flushHoldIfReady = (s) => {
      var u;
      if (this._holdOffset === 0 || !this.scrollElement || !this.options.enabled || !this._canWriteScroll() || ((u = this.scrollState) == null ? void 0 : u.phase) === "smooth") return;
      this._holdOffset = 0, this.scrollOffset !== null && this.scrollOffset < 0 && (this.scrollOffset = 0), this.notify(s);
      const d = this.getCommandWrittenOffset() ?? this.getScrollOffset();
      this._clampedAdjustment = this._clampedBy(d), this._scrollToOffset(d);
    }, this.rafId = null, this.getSize = () => this.options.enabled ? (this.scrollRect = this.scrollRect ?? this.options.initialRect, this.scrollRect[this.options.horizontal ? "width" : "height"]) : (this.scrollRect = null, 0), this.getScrollOffset = () => this.options.enabled ? (this.scrollOffset = this.scrollOffset ?? (typeof this.options.initialOffset == "function" ? this.options.initialOffset(this) : this.options.initialOffset), this.scrollOffset) : (this.scrollOffset = null, 0), this.getMeasurementOptions = Xn(
      () => [
        this.options.count,
        this.options.paddingStart,
        this.options.scrollMargin,
        this.options.getItemKey,
        this.options.enabled,
        this.options.lanes,
        this.options.laneAssignmentMode,
        this.options.gap
      ],
      (s, u, d, m, g, _, T, R) => (this.prevLanes !== void 0 && this.prevLanes !== _ && (this.lanesChangedFlag = !0), this.prevLanes = _, this.pendingMin = null, {
        count: s,
        paddingStart: u,
        scrollMargin: d,
        getItemKey: m,
        enabled: g,
        lanes: _,
        laneAssignmentMode: T,
        gap: R
      }),
      {
        key: !1
      }
    ), this.laneKey = (s, u) => this.options.laneAssignmentMode === "measured" ? u : s, this.isIndexInRange = (s) => s >= 0 && s < this.options.count, this.getMeasurements = Xn(
      () => [this.getMeasurementOptions(), this.itemSizeCacheVersion],
      (s, u) => {
        var d;
        const {
          count: m,
          paddingStart: g,
          scrollMargin: _,
          getItemKey: T,
          enabled: R,
          lanes: N,
          laneAssignmentMode: p,
          gap: A
        } = s, L = N === 1 && this.pendingResizes.length > 0 && this.canShiftFromPendingResizes() && this.pendingResizes.every(
          ({ index: D }) => Qn(this._singleLaneMeasurements.items[D]) === T(D)
        ) ? this.pendingResizes : null;
        this.builtMeasurementOptions = s, this.builtItemSizeCacheVersion = u, this.pendingResizes = [];
        const B = this.itemSizeCache;
        if (!R)
          return this.measurementsCache = [], this._singleLaneMeasurements = null, this.itemSizeCache.clear(), this.laneAssignments.clear(), this.initialMeasurementsCacheApplied = !1, [];
        if (p === "estimate" && this.laneAssignments.size > m)
          for (const D of this.laneAssignments.keys())
            typeof D == "number" && D >= m && this.laneAssignments.delete(D);
        this.lanesChangedFlag && (this.lanesChangedFlag = !1, this.lanesSettling = !0, this.measurementsCache = [], this._singleLaneMeasurements = null, this.itemSizeCache.clear(), this.laneAssignments.clear(), this.pendingMin = null), !this.initialMeasurementsCacheApplied && this.measurementsCache.length === 0 && !this.lanesSettling && (this.initialMeasurementsCacheApplied = !0, this.measurementsCache = this.options.initialMeasurementsCache, this.measurementsCache.forEach((D) => {
          this.itemSizeCache.set(D.key, D.size), N > 1 && (p === "measured" || D.index >= N) && D.index < m && Number.isInteger(D.lane) && D.lane >= 0 && D.lane < N && T(D.index) === D.key && this.laneAssignments.set(
            this.laneKey(D.index, D.key),
            D.lane
          );
        }));
        const q = this.lanesSettling ? 0 : this.pendingMin ?? 0;
        if (this.pendingMin = null, this.lanesSettling && this.measurementsCache.length === m && (this.lanesSettling = !1), N === 1 && L) {
          const { flat: D, items: V, built: it } = this._singleLaneMeasurements, Z = Array.from(
            new Set(L.map((ct) => ct.index))
          ).sort((ct, rt) => ct - rt), at = Z.map((ct) => {
            const rt = B.get(Qn(V[ct])), Q = typeof rt == "number" ? rt : this.options.estimateSize(ct), $ = Q - D[ct * 2 + 1];
            return D[ct * 2 + 1] = Q, $;
          });
          let Mt = 0;
          for (let ct = 0; ct < Z.length; ct++) {
            if (Mt += at[ct], Mt === 0) continue;
            const rt = ct + 1 < Z.length ? Z[ct + 1] + 1 : m;
            for (let Q = Z[ct] + 1; Q < rt; Q++) D[Q * 2] += Mt;
          }
          let ft = 0;
          for (const ct of it)
            ct < Z[0] ? it[ft++] = ct : V[ct] = Qn(V[ct]);
          it.length = ft, this._singleLaneMeasurements = { flat: D, items: V, built: it };
          const Ct = dg(V, D, it);
          return this.measurementsCache = Ct, Ct;
        }
        if (N === 1) {
          const D = m * 2;
          let V = (d = this._singleLaneMeasurements) == null ? void 0 : d.flat;
          if (!V || V.length < D) {
            const ft = new Float64Array(D);
            V && q > 0 && ft.set(V.subarray(0, q * 2)), V = ft;
          }
          const it = q === 0 ? new Array(m) : this._singleLaneMeasurements.items.slice();
          let Z;
          if (q === 0)
            Z = g + _;
          else {
            const ft = q - 1;
            Z = V[ft * 2] + V[ft * 2 + 1] + A;
          }
          for (let ft = q; ft < m; ft++) {
            const Ct = T(ft);
            it[ft] = Ct;
            const ct = B.get(Ct), rt = typeof ct == "number" ? ct : this.options.estimateSize(ft);
            V[ft * 2] = Z, V[ft * 2 + 1] = rt, Z += rt + A;
          }
          const at = q === 0 ? [] : this._singleLaneMeasurements.built.filter((ft) => ft < q);
          this._singleLaneMeasurements = { flat: V, items: it, built: at };
          const Mt = dg(it, V, at);
          return this.measurementsCache = Mt, Mt;
        }
        const U = this.measurementsCache.slice(0, q), J = new Array(N).fill(
          void 0
        ), j = new Float64Array(N);
        let F = 0;
        for (let D = 0; D < q; D++) {
          const V = U[D];
          V && (J[V.lane] === void 0 && F++, J[V.lane] = D, j[V.lane] = V.end);
        }
        for (let D = q; D < m; D++) {
          const V = T(D), it = this.laneKey(D, V), Z = this.laneAssignments.get(it);
          let at, Mt;
          const ft = p === "estimate" || B.has(V);
          if (Z !== void 0 && this.options.lanes > 1) {
            at = Z;
            const Q = J[at], $ = Q !== void 0 ? U[Q] : void 0;
            Mt = $ ? $.end + A : g + _;
          } else if (F === N) {
            let Q = 0, $ = j[0], Y = J[0];
            for (let I = 1; I < N; I++) {
              const P = j[I];
              (P < $ || P === $ && J[I] < Y) && (Q = I, $ = P, Y = J[I]);
            }
            at = Q, Mt = $ + A, ft && this.laneAssignments.set(it, at);
          } else
            at = J.indexOf(void 0), Mt = g + _, ft && this.laneAssignments.set(it, at);
          const Ct = B.get(V), ct = typeof Ct == "number" ? Ct : this.options.estimateSize(D), rt = Mt + ct;
          U[D] = {
            index: D,
            start: Mt,
            size: ct,
            end: rt,
            key: V,
            lane: at
          }, J[at] === void 0 && F++, J[at] = D, j[at] = rt;
        }
        return this.measurementsCache = U, this.laneLastIndex = J, U;
      },
      {
        key: !1,
        debug: () => this.options.debug
      }
    ), this.calculateRange = Xn(
      () => [
        this.getMeasurements(),
        this.getSize(),
        this.getScrollOffset(),
        this.options.lanes,
        // scrollOffset is measured in the scroll element and the layout total
        // from the list start, so the list ends scrollMargin further down.
        this._getLayoutTotalSize() + this.options.scrollMargin,
        this._trailing
      ],
      (s, u, d, m, g, _) => {
        if (s.length === 0 || u === 0)
          return this.range = null, null;
        const T = Math.max(g + _ - u, 0);
        return this.range = y1(
          s,
          u,
          Math.min(d, T),
          m,
          // Pass the typed array so binary search + forward-walk can read
          // start/end directly from Float64Array, skipping the Proxy traps.
          m === 1 && this._singleLaneMeasurements !== null ? this._singleLaneMeasurements.flat : null,
          this.laneLastIndex
        ), this.range;
      },
      {
        key: !1,
        debug: () => this.options.debug
      }
    ), this.getVirtualIndexes = Xn(
      () => {
        let s = null, u = null;
        const d = this.calculateRange();
        return d && (s = d.startIndex, u = d.endIndex), this.maybeNotify.updateDeps([this.isScrolling, s, u]), [
          this.options.rangeExtractor,
          this.options.overscan,
          this.options.count,
          s,
          u,
          this.options.lanes
        ];
      },
      (s, u, d, m, g, _) => m === null || g === null ? [] : s({
        startIndex: m,
        endIndex: g,
        overscan: u,
        count: d,
        lanes: _
      }),
      {
        key: !1,
        debug: () => this.options.debug
      }
    ), this.indexFromElement = (s) => {
      const u = this.options.indexAttribute, d = s.getAttribute(u);
      return d ? parseInt(d, 10) : (console.warn(
        `Missing attribute name '${u}={index}' on measured element.`
      ), -1);
    }, this.shouldMeasureDuringScroll = (s) => {
      var u, d;
      if (((u = this.scrollState) == null ? void 0 : u.phase) !== "smooth")
        return !0;
      const m = this.scrollState.index ?? ((d = this.getVirtualItemForOffset(this.scrollState.lastTargetOffset)) == null ? void 0 : d.index);
      if (m !== void 0 && this.range) {
        const g = Math.max(
          this.options.overscan,
          Math.ceil((this.range.endIndex - this.range.startIndex) / 2)
        ), _ = Math.max(0, m - g), T = Math.min(
          this.options.count - 1,
          m + g
        );
        return s >= _ && s <= T;
      }
      return !0;
    }, this.remeasureMountedRows = () => {
      this.elementsCache.forEach((s) => {
        this.observer.unobserve(s), this.observer.observe(s);
      });
    }, this.dropDisconnected = () => {
      this.elementsCache.forEach((s, u) => {
        s.isConnected || (this.observer.unobserve(s), this.elementsCache.delete(u));
      });
    }, this.measureElement = (s) => {
      if (!s) {
        this.dropDisconnected(), this._dropQueued || (this._dropQueued = !0, queueMicrotask(() => {
          this._dropQueued = !1, this.dropDisconnected();
        }));
        return;
      }
      if (!s.isConnected && !s.getAttribute(this.options.indexAttribute)) {
        const g = this.observer.isDelivering();
        queueMicrotask(() => {
          s.getAttribute(this.options.indexAttribute) ? g ? this.observer.asDelivery(() => this.measureElement(s)) : this.measureElement(s) : this.indexFromElement(s);
        });
        return;
      }
      const u = this.indexFromElement(s);
      if (!this.isIndexInRange(u)) return;
      const d = this.options.getItemKey(u), m = this.elementsCache.get(d);
      if (m !== s) {
        m && this.observer.unobserve(m);
        const g = this.elementKeys.get(s);
        g !== void 0 && this.elementsCache.get(g) === s && (this.elementsCache.delete(g), this.observer.unobserve(s)), this.observer.observe(s), this.elementsCache.set(d, s), this.elementKeys.set(s, d), g !== void 0 ? this._remountedNodes.delete(s) : m === void 0 && this.itemSizeCache.has(d) && this._remountedNodes.add(s);
      }
      s.isConnected && (!this.isScrolling || this.scrollState) && this.shouldMeasureDuringScroll(u) && this.resizeItem(u, this.options.measureElement(s, void 0, this));
    }, this.onlyPendingResizesSinceBuild = () => this.itemSizeCacheVersion === this.builtItemSizeCacheVersion + this.pendingResizes.length, this.canShiftFromPendingResizes = () => (this.options.lanes === 1 ? this._singleLaneMeasurements !== null : this.options.laneAssignmentMode === "estimate") && !this.lanesChangedFlag && !this.lanesSettling && this.getMeasurementOptions() === this.builtMeasurementOptions && this.onlyPendingResizesSinceBuild(), this.callbackItem = (s, u, d, m) => {
      const g = this.measurementsCache[s];
      return g && g.start === d && g.size === m ? g : {
        index: s,
        key: u,
        start: d,
        size: m,
        end: d + m,
        lane: (g == null ? void 0 : g.lane) ?? 0
      };
    }, this.resizeItem = (s, u) => {
      var d, m, g, _;
      if (!this.isIndexInRange(s)) return;
      (this.getMeasurementOptions() !== this.builtMeasurementOptions || !this.onlyPendingResizesSinceBuild()) && this.getMeasurements();
      let T = 0;
      const R = this.options.lanes === 1 ? 0 : ((d = this.measurementsCache[s]) == null ? void 0 : d.lane) ?? 0, N = this.options.anchorTo === "end" && this.options.lanes === 1 && !ki(this.scrollState) && this.canShiftFromPendingResizes();
      let p = 0;
      if ((m = this._resizeBatch) != null && m.sync || N)
        if (this.canShiftFromPendingResizes())
          for (const j of this.pendingResizes)
            j.index < s && j.lane === R && (T += j.delta), p += j.delta;
        else
          this.getMeasurements();
      let A, L, B;
      const q = (g = this._singleLaneMeasurements) == null ? void 0 : g.flat;
      if (this.options.lanes === 1 && q != null)
        B = this.options.getItemKey(s), L = q[s * 2] + T, A = q[s * 2 + 1];
      else {
        const j = this.measurementsCache[s];
        if (!j) return;
        B = j.key, L = j.start + T, A = j.size;
      }
      const U = this.itemSizeCache.get(B) ?? A, J = u - U;
      if (J !== 0) {
        const j = N ? this.singleLaneTotalSize(p) : void 0, F = this.options.anchorTo === "end" && !ki(this.scrollState) && this.getVirtualDistanceFromEnd(j) <= this.options.scrollEndThreshold, D = F ? j ?? this._getLayoutTotalSize() : 0, V = F && N ? this.singleLaneTotalSize(p + J) : void 0, it = this.getScrollOffset(), at = this._measuringRemount || !this.itemSizeCache.has(B) ? (
          // First measurement: compensate any item whose top sits above the
          // fold — the estimate→actual delta must be corrected regardless of
          // scroll direction, since the whole estimated block was above it.
          // The same holds for a remounted row: the cached size is all the
          // layout had for it while it was out of the range.
          L < it
        ) : (
          // Re-measurement: only compensate an item that is ENTIRELY above the
          // fold. An item that merely *spans* the fold (top above, bottom
          // below — e.g. a streaming chat message growing at its bottom)
          // changes size *below* the anchor point, so shifting scrollTop by the
          // delta would drag the viewport downward on every growth (#1218).
          // Also skip during backward scroll to avoid the "items jump while
          // scrolling up" cascade.
          L + U <= it && this.scrollDirection !== "backward"
        ), Mt = !ki(this.scrollState) && (this.shouldAdjustScrollPositionOnItemSizeChange !== void 0 ? this.shouldAdjustScrollPositionOnItemSizeChange(
          // The callback expects a VirtualItem; build one lazily only
          // when the consumer actually supplied a custom predicate. The
          // cached one is stale once an earlier entry of this batch
          // shifted it, or this row was resized since the last build.
          this.callbackItem(s, B, L, U),
          J,
          this
        ) : at);
        (this.pendingMin === null || s < this.pendingMin) && (this.pendingMin = s), this.itemSizeCache.set(B, u), this.itemSizeCacheVersion++, this.pendingResizes.push({ index: s, delta: J, lane: R });
        let ft = !1;
        if (this._awaitingCommandReadBack() || (F ? ft = this.applyScrollAdjustment(
          (V ?? this._getLayoutTotalSize()) - D
        ) : Mt && (ft = this.applyScrollAdjustment(J))), this._resizeBatch) {
          this._resizeBatch.notify = !0, (_ = this._resizeBatch).sync || (_.sync = ft);
          return;
        }
        this.notify(ft), this._noteClampMax(), this._flushHoldIfReady(!0), this._retryClampedAdjustment();
      } else if (!this.options.useCachedMeasurements) {
        this.itemSizeCache.has(B) || this.itemSizeCache.set(B, u);
        const j = this.laneKey(s, B);
        if (this.options.lanes > 1 && !this.laneAssignments.has(j)) {
          const F = this.getMeasurements()[s];
          F && this.laneAssignments.set(j, F.lane);
        }
      }
    }, this.getVirtualItems = Xn(
      () => [this.getVirtualIndexes(), this.getMeasurements(), this._holdOffset],
      (s, u, d) => {
        const m = [];
        for (let g = 0, _ = s.length; g < _; g++) {
          const T = s[g], R = u[T];
          m.push(
            d === 0 ? R : {
              ...R,
              start: R.start - d,
              end: R.end - d
            }
          );
        }
        return m;
      },
      {
        key: !1,
        debug: () => this.options.debug
      }
    ), this.getVirtualItemForOffset = (s) => {
      var u;
      const d = this.getMeasurements();
      if (d.length === 0)
        return;
      const m = (u = this._singleLaneMeasurements) == null ? void 0 : u.flat, g = this.options.lanes === 1 && m != null, _ = Or(
        0,
        d.length - 1,
        g ? (T) => m[T * 2] : (T) => hg(d[T]).start,
        s
      );
      return hg(d[_]);
    }, this._noteClampMax = () => {
      if (!this._awaitingCommandReadBack()) return;
      const s = this._elementMaxScrollOffset();
      if (s === null) return;
      const u = this.pendingWrite, d = Math.max(s, 0) + this._holdOffset;
      if (d >= u.target) return;
      const m = u.lowMaxes ?? (u.lowMaxes = []);
      m[m.length - 1] !== d && m.push(d);
    }, this.getMaxScrollOffset = () => (this._elementMaxScrollOffset() ?? 0) + this._holdOffset, this._toLayoutOffset = (s) => {
      var u;
      let d = s + this._holdOffset;
      return ((u = this.pendingScrollAnchor) == null ? void 0 : u.kind) === "anchor" && (d += this.pendingScrollAnchor.delta), d;
    }, this._readTrailing = (s) => {
      if (s === null) return;
      const u = s + this.getSize() - this._drawnListEnd;
      this._trailing = u > 0 ? u : 0;
    }, this._elementMaxScrollOffset = () => {
      const s = this.scrollElement;
      if (s === null) return null;
      if ("scrollHeight" in s)
        return this.options.horizontal ? s.scrollWidth - s.clientWidth : s.scrollHeight - s.clientHeight;
      if ("document" in s) {
        const u = s.document.documentElement;
        return this.options.horizontal ? u.scrollWidth - s.innerWidth : u.scrollHeight - s.innerHeight;
      }
      return null;
    }, this._momentumStop = null, this._stopMomentum = (s) => {
      const u = this.scrollElement, d = this.targetWindow;
      if (u === null || d === null) return;
      const m = "document" in u ? u.document.scrollingElement : u;
      if (!(m != null && m.style)) return;
      if (this._momentumStop) {
        this._momentumStop.done = s;
        return;
      }
      const { style: g } = m, _ = this.options.horizontal ? "overflow-x" : "overflow-y", T = g.getPropertyValue(_), R = g.getPropertyPriority(_), N = () => this.options.horizontal ? m.clientHeight : m.clientWidth, p = N();
      if (g.setProperty(_, "hidden", "important"), N() !== p) {
        g.setProperty(_, T, R);
        return;
      }
      const A = {
        // False when the app replaced the hidden value: the fling may not
        // have stopped.
        restore: () => g.getPropertyValue(_) !== "hidden" || g.getPropertyPriority(_) !== "important" ? !1 : (g.setProperty(_, T, R), !0),
        done: s
      };
      this._momentumStop = A, d.requestAnimationFrame(
        () => d.requestAnimationFrame(() => {
          this._momentumStop === A && (this._momentumStop = null, A.restore() && A.done());
        })
      );
    }, this._isUnscrollable = () => {
      if (this._getLayoutTotalSize() + this.options.scrollMargin - this.getSize() > 0 || this._drawnListEnd !== Math.max(this._getLayoutTotalSize() - this._holdOffset, 0) + this.options.scrollMargin)
        return !1;
      const u = this._elementMaxScrollOffset();
      return u !== null && u <= 0.5;
    }, this._clampedBy = (s) => {
      const u = this._elementMaxScrollOffset();
      if (u === null) return null;
      const d = u + this._holdOffset;
      return s > d + 0.5 ? { target: s, maxAtWrite: d } : null;
    }, this.getVirtualDistanceFromEnd = (s = this._getLayoutTotalSize()) => Math.max(
      s + this.options.scrollMargin - this.getSize() - this.getScrollOffset(),
      0
    ), this.getDistanceFromEnd = () => Math.max(this.getMaxScrollOffset() - this.getScrollOffset(), 0), this.isAtEnd = (s = this.options.scrollEndThreshold) => this.getDistanceFromEnd() <= s, this.getOffsetForAlignment = (s, u, d = 0) => {
      if (!this.scrollElement) return 0;
      const m = this.getSize(), g = this.getScrollOffset();
      u === "auto" && (u = s >= g + m ? "end" : "start"), u === "center" ? s += (d - m) / 2 : u === "end" && (s -= m);
      const _ = this.getMaxScrollOffset();
      return Math.max(Math.min(_, s), 0);
    }, this.getOffsetForIndex = (s, u = "auto") => this._getOffsetForIndex(s, u), this.scrollToOffset = (s, {
      align: u = "start",
      behavior: d = "auto",
      onSettled: m
    } = {}) => {
      this._startScroll(
        { index: null, align: u },
        this.getOffsetForAlignment(s, u),
        d,
        "absolute",
        m
      );
    }, this.scrollToIndex = (s, {
      align: u = "auto",
      behavior: d = "auto",
      onSettled: m
    } = {}) => {
      s = Math.max(0, Math.min(s, this.options.count - 1));
      const g = this.getOffsetForIndex(s, u);
      if (!g) {
        m && queueMicrotask(() => m(!1));
        return;
      }
      const [_] = g, T = u === "auto" ? this.getAutoEdge(s) : void 0;
      this._startScroll(
        { index: s, align: u, autoEdge: T },
        _,
        d,
        "absolute",
        m
      );
    }, this.scrollBy = (s, { behavior: u = "auto", onSettled: d } = {}) => {
      const m = this.getOffsetForAlignment(
        (this.getCommandWrittenOffset() ?? this.getScrollOffset()) + s,
        "start"
      );
      this._startScroll(
        { index: null, align: "start" },
        m,
        u,
        "relative",
        d
      );
    }, this.scrollToEnd = ({ behavior: s = "auto", onSettled: u } = {}) => {
      if (this.options.count > 0) {
        this._startScroll(
          { index: this.options.count - 1, align: "end", toEnd: !0 },
          Math.max(this.getMaxScrollOffset(), 0),
          s,
          "absolute",
          u
        );
        return;
      }
      this._startScroll(
        { index: null, align: "start", toEnd: !0 },
        this.getOffsetForAlignment(
          Math.max(this.getTotalSize() - this.getSize(), 0),
          "start"
        ),
        s,
        "absolute",
        u
      );
    }, this.cancelScroll = () => {
      this.rafId != null && this.targetWindow && (this.targetWindow.cancelAnimationFrame(this.rafId), this.rafId = null), this.scrollState = null;
    }, this.getTotalSize = () => {
      const s = Math.max(this._getLayoutTotalSize() - this._holdOffset, 0);
      return this._drawnListEnd = s + this.options.scrollMargin, s;
    }, this.pendingItemForOffset = (s) => {
      const { flat: u, items: d } = this._singleLaneMeasurements, m = (_) => {
        let T = u[_ * 2];
        for (const R of this.pendingResizes)
          R.index < _ && (T += R.delta);
        return T;
      };
      let g = Or(
        0,
        this.options.count - 1,
        m,
        s
      );
      for (; g + 1 < this.options.count && m(g + 1) === m(g); )
        g++;
      return {
        key: Qn(d[g]),
        start: m(g),
        index: g
      };
    }, this.singleLaneTotalSize = (s) => {
      const u = this._singleLaneMeasurements.flat, d = this.options.count - 1;
      return Math.max(
        u[d * 2] + u[d * 2 + 1] + s - this.options.scrollMargin + this.options.paddingEnd,
        0
      );
    }, this._getLayoutTotalSize = () => {
      var s, u;
      const d = this.getMeasurements();
      let m;
      if (d.length === 0)
        m = this.options.scrollMargin + this.options.paddingStart;
      else if (this.options.lanes === 1) {
        const g = d.length - 1, _ = (s = this._singleLaneMeasurements) == null ? void 0 : s.flat;
        _ != null ? m = _[g * 2] + _[g * 2 + 1] : m = ((u = d[g]) == null ? void 0 : u.end) ?? 0;
      } else {
        m = -1 / 0;
        for (const g of this.laneLastIndex)
          g !== void 0 && (m = Math.max(m, d[g].end));
      }
      return Math.max(
        m - this.options.scrollMargin + this.options.paddingEnd,
        0
      );
    }, this.takeSnapshot = () => {
      var s;
      const u = [];
      if (this.itemSizeCache.size === 0) return u;
      const d = this.getMeasurements(), m = this.options.lanes === 1 ? (s = this._singleLaneMeasurements) == null ? void 0 : s.items : null;
      for (let g = 0; g < d.length; g++) {
        const _ = m ? Qn(m[g]) : d[g].key;
        if (this.itemSizeCache.has(_)) {
          const T = d[g];
          u.push({
            index: T.index,
            key: T.key,
            start: T.start,
            size: T.size,
            end: T.end,
            lane: T.lane
          });
        }
      }
      return u;
    }, this._scrollToOffset = (s, {
      adjustments: u,
      behavior: d
    } = {}) => {
      const m = {
        target: s + (u ?? 0),
        smooth: d === "smooth"
      };
      this.pendingWrite = m, this.options.scrollToFn(
        s - this._holdOffset,
        { behavior: d, adjustments: u },
        this
      );
      const g = this._readElementOffset();
      return g !== null && (this._lastSeenOffset = g), m;
    }, this.getCommandWrittenOffset = () => this.scrollState !== null && this.pendingWrite !== null && !this.pendingWrite.smooth ? this.pendingWrite.target : null, this._awaitingCommandReadBack = () => {
      const s = this.getCommandWrittenOffset();
      return !(Cs() && this._iosGesture.dragging()) && s !== null && !xl(s, this.getScrollOffset());
    }, this._followOffsetTarget = (s) => {
      this.scrollState !== null && this.scrollState.index == null && (this.scrollState.lastTargetOffset += s);
    }, this._landedBeforeAnchor = (s, u) => s.phase !== "queued" && (s.stableFrames > 0 || xl(this.getScrollOffset() - u, s.lastTargetOffset)), this._followAnchor = (s) => {
      this._followOffsetTarget(s);
      const u = this.scrollState;
      (u == null ? void 0 : u.index) != null && !u.toEnd && this._landedBeforeAnchor(u, s) && (u.reached = !0, this.scrollState = null);
    }, this.measure = ({ keepMeasured: s = !1 } = {}) => {
      this.pendingMin = null, s || (this.itemSizeCache.clear(), this.laneAssignments.clear()), this.itemSizeCacheVersion++, this.notify(!1);
    }, this.setOptions(h);
  }
  // The in-flight command. Assigning here is the one way a command ends,
  // whichever code path ends it, so its `onSettled` is called from the setter. A
  // microtask keeps it out of the operation that ended the command, which
  // may still be updating the position or about to notify.
  get scrollState() {
    return this._scrollState;
  }
  set scrollState(h) {
    const s = this._scrollState;
    if (this._scrollState = h, (s == null ? void 0 : s.phase) === "smooth" && (h == null ? void 0 : h.phase) !== "smooth" && this.remeasureMountedRows(), s !== null && s !== h && s.onSettled) {
      const { onSettled: u, reached: d = !1 } = s;
      queueMicrotask(() => u(d));
    }
  }
  /**
   * @deprecated Always 0: a scroll correction is folded into `scrollOffset`
   * at once, so there is never an outstanding adjustment to add to it. Read
   * `scrollOffset` alone.
   */
  get scrollAdjustments() {
    return 0;
  }
  // Returns `true` when it performed a synchronous `scrollTop` write this
  // tick, `false` when the delta was zero or the write was deferred (iOS).
  // `resizeItem` uses that to decide whether the follow-up `notify` must be
  // synchronous so the grown transforms commit in the same paint (#1227).
  applyScrollAdjustment(h, s) {
    if (h === 0) return !1;
    if (this._followOffsetTarget(h), this._canWriteScroll()) {
      const u = this.getScrollOffset();
      this._clampedAdjustment = this._clampedBy(u + h);
      const d = this._scrollToOffset(u, {
        adjustments: h,
        behavior: s
      });
      d.target < 0 && (d.target = 0);
      const m = this.scrollState;
      return m !== null && m.index == null && m.lastTargetOffset < 0 && (m.lastTargetOffset = 0), this.scrollOffset !== null && (this.pendingWrite === d && (this.scrollOffset += h), this.scrollOffset < 0 && (this.scrollOffset = 0)), !0;
    } else
      return this._holdOffset += h, this.scrollOffset !== null && (this.scrollOffset += h), !0;
  }
  scheduleScrollReconcile() {
    if (!this.targetWindow) {
      this.scrollState = null;
      return;
    }
    this.rafId == null && (this.rafId = this.targetWindow.requestAnimationFrame(() => {
      this.rafId = null, this.reconcileScroll();
    }));
  }
  getScrollStateTarget(h) {
    const s = h.index == null ? void 0 : h.toEnd ? [Math.max(this.getMaxScrollOffset(), 0)] : this._getOffsetForIndex(h.index, h.align, h.autoEdge);
    return s ? s[0] : h.lastTargetOffset;
  }
  reconcileScroll() {
    if (!this.scrollState || !this.scrollElement) return;
    if (this.options.count === 0 && this.scrollState.index != null && !this.scrollState.toEnd) {
      this.scrollState = null;
      return;
    }
    if (this.now() - this.scrollState.startedAt > 5e3) {
      this.scrollState = null;
      return;
    }
    if (this.scrollState.phase === "queued") {
      this.scheduleScrollReconcile();
      return;
    }
    this.scrollState.toEnd && this.scrollState.index == null && this.options.count > 0 && (this.scrollState.index = this.options.count - 1, this.scrollState.align = "end"), this.getMeasurements();
    const u = this.getScrollStateTarget(this.scrollState), d = this.scrollState.index == null ? 1 : this.options.useAnimationFrameWithResizeObserver ? 3 : 2, m = u !== this.scrollState.lastTargetOffset;
    if (!m && xl(u, this.getScrollOffset())) {
      if (this.scrollState.phase === "smooth" ? (this.scrollState.phase = "smoothLanded", this.remeasureMountedRows()) : this.scrollState.phase === "smoothFinishing" && (this.scrollState.phase = "instant"), this.scrollState.stableFrames++, this.scrollState.stableFrames >= d) {
        const g = this.scrollState;
        g.reached = !0, this.getScrollOffset() !== u && this._scrollToOffset(u, { behavior: "auto" }), this.scrollState === g && (this.scrollState = null);
        return;
      }
    } else if (this.scrollState.stableFrames = 0, m) {
      const g = this.getSize() || 600, _ = Math.abs(u - this.getScrollOffset()), T = ki(this.scrollState) && _ > g;
      this.scrollState.lastTargetOffset = u, T ? this.scrollState.phase = "smooth" : this.scrollState.phase === "smooth" ? (this.scrollState.phase = "smoothFinishing", this.remeasureMountedRows()) : this.scrollState.phase === "smoothLanded" && (this.scrollState.phase = "instant"), this._clampedAdjustment = null, this._scrollToOffset(u, {
        behavior: T ? "smooth" : "auto"
      });
    } else // A correction moved the element and not the target: a row in
    // another lane, or deltas that cancel out at the target. Nothing
    // else would bring the element back.
    this.scrollState.index != null && this.scrollState.phase === "instant" && this.pendingWrite === null && this._canWriteScroll() && (this._clampedAdjustment = null, this._scrollToOffset(u, { behavior: "auto" }));
    this.scheduleScrollReconcile();
  }
  // The edge of the viewport an item is past, which is the edge `auto`
  // brings it to. None for an item in view, or one that fills the viewport.
  getAutoEdge(h) {
    const s = this.getMeasurements()[Math.max(0, Math.min(h, this.options.count - 1))];
    if (!s) return;
    const u = this.getSize(), d = this.getScrollOffset(), m = d + this.options.scrollPaddingStart, g = d + u - this.options.scrollPaddingEnd;
    if (!(u > 0 && s.size > g - m && s.start <= m && s.end >= g)) {
      if (s.end >= g) return "end";
      if (s.start <= m) return "start";
    }
  }
  // `autoEdge`: the edge an in-flight `auto` command brings the item to (see
  // `ScrollState`), in place of the one the current position gives.
  _getOffsetForIndex(h, s, u = s === "auto" ? this.getAutoEdge(h) : void 0) {
    h = Math.max(0, Math.min(h, this.options.count - 1));
    const d = this.getSize(), m = this.getScrollOffset(), g = this.getMeasurements()[h];
    if (!g) return;
    if (s === "auto") {
      if (u === void 0) return [m, s];
      const T = d <= 0 || g.size <= d - this.options.scrollPaddingStart - this.options.scrollPaddingEnd;
      s = u === "end" && T ? "end" : "start";
    }
    if (s === "end" && h === this.options.count - 1) {
      const T = this.getMaxScrollOffset(), {
        lanes: R,
        paddingEnd: N,
        scrollMargin: p,
        scrollPaddingStart: A,
        scrollPaddingEnd: L
      } = this.options, B = g.end + L - d;
      let q = T - N + L;
      if (R > 1 && Math.min(q, T) + A > g.start) {
        const U = this._getLayoutTotalSize() + p - N;
        q = Math.max(q - (U - g.end), B);
      }
      return q = Math.min(q, T), q + A >= g.end && (q = B), [Math.max(Math.min(q, T), 0), s];
    }
    const _ = s === "end" ? g.end + this.options.scrollPaddingEnd : g.start - this.options.scrollPaddingStart;
    return [
      this.getOffsetForAlignment(_, s, g.size),
      s
    ];
  }
  // Every scroll command starts here: it becomes the in-flight command,
  // writes its first target and leaves reconcile to retarget and retire it.
  //
  // Targets are layout offsets. A correction held for the wheel is written
  // before the command (below). One held for a touch or a bounce is not
  // dropped by a command: the write lands the element `_holdOffset` short
  // of the target, under the rows exposed shifted by the same amount, and
  // the flush moves both together once a write is possible. Unless the
  // target is less than the hold (below).
  //
  // An index or end target that is already at its offset starts a smooth
  // scroll as landed; an offset target never does, so its first scroll
  // event is read as the user's (see the scroll handler in `_willUpdate`).
  _startScroll(h, s, u, d, m) {
    this._wheelTimer !== null && this.targetWindow && (this.targetWindow.clearTimeout(this._wheelTimer), this._wheelTimer = null, this.scrollState = null, this._flushHoldIfReady(!0)), this.pendingScrollAnchor = null, this._clampedAdjustment = null;
    const g = this._iosGesture.tail();
    if (d === "absolute" && g !== null) {
      if (g === "fling" && l1()) {
        this._stopMomentum(() => {
          const _ = this.scrollState;
          (_ == null ? void 0 : _.phase) !== "queued" || // A finger came down: it owns the scroll until it lifts.
          this._iosGesture.tail() !== "fling" || // In a bounce WebKit can drop the write (#1287): the tail
          // decides, as without the stop. (Not `flingCaught`: our stop
          // also ends the fling at speed, so a slow frame would read as
          // a catch and the tail would drop the command.)
          this._reportedOverscroll || (this._iosGesture.end(), this._flushHoldIfReady(!0), this._writeAwaitingCommand());
        }), this.scrollState = {
          ...h,
          startedAt: this.now(),
          lastTargetOffset: s,
          stableFrames: 0,
          phase: "queued",
          behavior: u,
          samples: [],
          onSettled: m
        }, this.scheduleScrollReconcile();
        return;
      }
      this._iosGesture.end();
    }
    s < this._holdOffset && this._canWriteScroll() && (this.scrollState = null, this._flushHoldIfReady(!0), this._clampedAdjustment = null, s = Math.min(s, Math.max(this.getMaxScrollOffset(), 0))), this.scrollState = {
      ...h,
      startedAt: this.now(),
      lastTargetOffset: s,
      stableFrames: 0,
      behavior: u,
      phase: gg(
        u,
        h.index != null && xl(s, this.getScrollOffset())
      ),
      onSettled: m
    }, this._scrollToOffset(s, { behavior: u }), this.scheduleScrollReconcile();
  }
}
const Or = (o, h, s, u) => {
  for (; o <= h; ) {
    const d = (o + h) / 2 | 0, m = s(d);
    if (m < u)
      o = d + 1;
    else if (m > u)
      h = d - 1;
    else
      return d;
  }
  return o > 0 ? o - 1 : 0;
};
function v1(o, h, s) {
  let u = 0;
  for (; u <= h; ) {
    const d = (u + h) / 2 | 0, m = o[d * 2];
    if (m < s)
      u = d + 1;
    else if (m > s)
      h = d - 1;
    else
      return d;
  }
  return u > 0 ? u - 1 : 0;
}
function y1(o, h, s, u, d, m) {
  const g = o.length - 1;
  if (o.length <= u)
    return { startIndex: 0, endIndex: g };
  if (u === 1 && d !== null) {
    const N = v1(
      d,
      g,
      s
    );
    let p = N;
    const A = s + h;
    for (; p < g && d[p * 2] + d[p * 2 + 1] < A; )
      p++;
    return { startIndex: N, endIndex: p };
  }
  let T = Or(0, g, (N) => o[N].start, s), R = T;
  if (u === 1)
    for (; R < g && o[R].end < s + h; )
      R++;
  else if (u > 1) {
    const N = Array(u).fill(0);
    for (; R < g && N.some(
      (A, L) => A < s + h && (m[L] ?? -1) >= R
    ); ) {
      const A = o[R];
      N[A.lane] = A.end, R++;
    }
    const p = Array(u).fill(s + h);
    for (; T >= 0 && p.some((A) => A >= s); ) {
      const A = o[T];
      p[A.lane] = A.start, T--;
    }
    T = Math.max(0, T - T % u), R = Math.min(g, R + (u - 1 - R % u));
  }
  return { startIndex: T, endIndex: R };
}
const br = typeof document < "u" ? K.useLayoutEffect : K.useEffect;
function p1({
  useFlushSync: o = !0,
  directDomUpdates: h = !1,
  directDomUpdatesMode: s = "transform",
  ...u
}) {
  const [, d] = K.useReducer((L) => L + 1, 0), m = K.useRef(d).current, g = K.useRef({
    enabled: h,
    mode: s,
    container: null,
    lastSize: null,
    // Keyed by the element itself so a remounted node (same key, new DOM
    // node — e.g. when `enabled` is toggled off then on) is treated as fresh
    // and gets its style written.
    lastPositions: /* @__PURE__ */ new WeakMap(),
    // The range and `isScrolling` of the last render.
    renderedRange: null
  });
  g.current.enabled = h, g.current.mode = s;
  const _ = K.useRef(!1), T = (L) => {
    const B = g.current;
    if (!B.enabled || !B.container) return;
    const q = L.getTotalSize();
    if (q !== B.lastSize) {
      B.lastSize = q;
      const U = L.options.horizontal ? "width" : "height";
      B.container.style[U] = `${q}px`;
    }
  }, R = (L, B, q) => {
    const U = g.current, J = !!L.options.horizontal, j = B.start - L.options.scrollMargin;
    U.lastPositions.get(q) !== j && (U.lastPositions.set(q, j), U.mode === "transform" ? q.style.transform = J ? `translate3d(${j}px, 0, 0)` : `translate3d(0, ${j}px, 0)` : q.style[J ? "left" : "top"] = `${j}px`);
  }, N = (L) => {
    const B = g.current;
    if (!(!B.enabled || !B.container)) {
      T(L);
      for (const q of L.getVirtualItems()) {
        const U = L.elementsCache.get(q.key);
        U && R(L, q, U);
      }
    }
  }, p = {
    ...u,
    onChange: (L, B) => {
      var q;
      const U = g.current;
      let J = !0;
      if (U.enabled) {
        N(L);
        const j = L.range, F = U.renderedRange;
        J = !F || F.isScrolling !== L.isScrolling || F.startIndex !== (j == null ? void 0 : j.startIndex) || F.endIndex !== (j == null ? void 0 : j.endIndex);
      }
      J && (o && B && !_.current ? ky.flushSync(m) : m()), (q = u.onChange) == null || q.call(u, L, B);
    }
  }, [A] = K.useState(() => {
    const L = new g1(
      p
    ), B = L.measureElement;
    return L.measureElement = (q) => {
      _.current = !0;
      try {
        B(q);
      } finally {
        _.current = !1;
      }
      const U = g.current;
      if (q !== null && U.enabled && U.container) {
        const J = L.measurementsCache[L.indexFromElement(q)];
        J && R(L, J, q);
      }
    }, Object.assign(L, {
      containerRef: (q) => {
        const U = g.current;
        U.container = q, U.lastSize = null, q !== null && N(L);
      }
    });
  });
  if (A.setOptions(p), h) {
    const L = A.calculateRange();
    g.current.renderedRange = L && {
      startIndex: L.startIndex,
      endIndex: L.endIndex,
      isScrolling: A.isScrolling
    };
  }
  return br(() => A._didMount(), []), br(() => (T(A), A._willUpdate())), br(() => {
    N(A);
  }), A;
}
function S1(o) {
  return p1({
    observeElementRect: s1,
    observeElementOffset: r1,
    scrollToFn: h1,
    ...o
  });
}
function b1(o, h = !1) {
  return window.__TAURI_INTERNALS__.transformCallback(o, h);
}
async function Jt(o, h = {}, s) {
  return window.__TAURI_INTERNALS__.invoke(o, h, s);
}
function vg(o, h = "asset") {
  return window.__TAURI_INTERNALS__.convertFileSrc(o, h);
}
function _1() {
  return !!(globalThis || window).isTauri;
}
var yg;
(function(o) {
  o.WINDOW_RESIZED = "tauri://resize", o.WINDOW_MOVED = "tauri://move", o.WINDOW_CLOSE_REQUESTED = "tauri://close-requested", o.WINDOW_DESTROYED = "tauri://destroyed", o.WINDOW_FOCUS = "tauri://focus", o.WINDOW_BLUR = "tauri://blur", o.WINDOW_SCALE_FACTOR_CHANGED = "tauri://scale-change", o.WINDOW_THEME_CHANGED = "tauri://theme-changed", o.WINDOW_CREATED = "tauri://window-created", o.WINDOW_SUSPENDED = "tauri://suspended", o.WINDOW_RESUMED = "tauri://resumed", o.WEBVIEW_CREATED = "tauri://webview-created", o.DRAG_ENTER = "tauri://drag-enter", o.DRAG_OVER = "tauri://drag-over", o.DRAG_DROP = "tauri://drag-drop", o.DRAG_LEAVE = "tauri://drag-leave";
})(yg || (yg = {}));
async function E1(o, h) {
  window.__TAURI_EVENT_PLUGIN_INTERNALS__.unregisterListener(o, h), await Jt("plugin:event|unlisten", {
    event: o,
    eventId: h
  });
}
async function pg(o, h, s) {
  var u;
  const d = (u = void 0) !== null && u !== void 0 ? u : { kind: "Any" };
  return Jt("plugin:event|listen", {
    event: o,
    target: d,
    handler: b1(h)
  }).then((m) => async () => E1(o, m));
}
async function Sg(o = {}) {
  return typeof o == "object" && Object.freeze(o), await Jt("plugin:dialog|save", { options: o });
}
const x1 = (o) => /^[a-z0-9]+(?:-[a-z0-9]+)*$/.test(o) ? o : (o.match(/\d+[xX]\d+|[A-Z]?[a-z]+|[A-Z]|\d+/g) ?? []).join("-").toLowerCase();
function z1(o, h, s = []) {
  if (h == null)
    throw new Error("[lucide]: iconNode is required when icon name is used");
  return {
    name: x1(o),
    size: 24,
    node: h,
    ...s.length > 0 ? { aliases: s } : {}
  };
}
const T1 = (o) => {
  let h = "", s = !1;
  for (const u of o) {
    if (u === "-" || u === "_" || u <= " ") {
      s = h.length > 0;
      continue;
    }
    h.length === 0 ? h += u.toLowerCase() : h += s ? u.toUpperCase() : u, s = !1;
  }
  return h;
}, O1 = (o) => {
  const h = T1(o);
  return h.charAt(0).toUpperCase() + h.slice(1);
}, Nr = (...o) => {
  const h = /* @__PURE__ */ new Set();
  for (const s of o)
    if (typeof s == "string")
      for (const u of s.split(/\s+/))
        u && h.add(u);
  return [...h].join(" ");
}, Kn = {
  xmlns: "http://www.w3.org/2000/svg",
  width: 24,
  height: 24,
  viewBox: "0 0 24 24",
  fill: "none",
  stroke: "currentColor",
  "stroke-width": 2,
  "stroke-linecap": "round",
  "stroke-linejoin": "round"
};
function _r(o) {
  return o != null;
}
function N1(o, h = {}) {
  var A, L;
  const s = h.attributeNames ?? {}, u = (B) => s[B] ?? B, d = o.size ?? o.width ?? Kn.width, m = o.size ?? o.height ?? Kn.height, g = ((A = o.aliases) == null ? void 0 : A.filter((B) => typeof B == "string" && B.trim() !== "").map((B) => `lucide-${B}`)) ?? [], _ = [...o.name ? [`lucide-${o.name}`] : [], ...g], T = ((L = h.className) == null ? void 0 : L.split(" ").filter(Boolean)) ?? [], R = h.includeDefaultClasses === !1 ? Nr(...T) : Nr("lucide", ..._, ...T);
  let N = h.strokeWidth ?? Kn["stroke-width"];
  if (h.absoluteStrokeWidth) {
    const B = Number(N) * Number(o.size ?? o.width ?? Kn.width) / Number(h.size ?? h.width ?? Kn.width);
    Number.isFinite(B) && (N = B);
  }
  return [
    "svg",
    {
      ...Object.entries(Kn).reduce((B, [q, U]) => (B[u(q)] = U, B), {}),
      ..."color" in h && h.color && {
        [u("stroke")]: h.color
      },
      ..."size" in h && _r(h.size) && {
        [u("width")]: h.size,
        [u("height")]: h.size
      },
      ..."width" in h && _r(h.width) && {
        [u("width")]: h.width
      },
      ..."height" in h && _r(h.height) && {
        [u("height")]: h.height
      },
      [u("stroke-width")]: N,
      ...R && {
        [u("class")]: R
      },
      [u("viewBox")]: `0 0 ${d} ${m}`,
      ...h.hasA11yProp === !1 ? {
        [u("aria-hidden")]: "true"
      } : {},
      ..."attributes" in h && h.attributes
    },
    o.node.map((B) => {
      const [q, U, J] = B, j = h.nonScalingStroke ? { [u("vector-effect")]: "non-scaling-stroke", ...U } : U;
      return J ? [q, j, J] : [q, j];
    })
  ];
}
function j1(o, h = {}) {
  return N1(o, {
    ...h,
    attributeNames: {
      ...h.attributeNames,
      class: "className",
      "stroke-width": "strokeWidth",
      "stroke-linecap": "strokeLinecap",
      "stroke-linejoin": "strokeLinejoin",
      "vector-effect": "vectorEffect"
    }
  });
}
const M1 = (o) => {
  if (o == null || typeof o != "object")
    return !1;
  for (const h in o)
    if (Object.prototype.hasOwnProperty.call(o, h) && (h.startsWith("aria-") || h === "role" || h === "title") && o[h] != null)
      return !0;
  return !1;
}, A1 = K.createContext({}), C1 = () => K.useContext(A1), D1 = K.forwardRef(
  ({
    color: o,
    size: h,
    width: s,
    height: u,
    strokeWidth: d,
    absoluteStrokeWidth: m,
    nonScalingStroke: g,
    className: _ = "",
    children: T,
    iconNode: R = [],
    icon: N = {
      node: R,
      aliases: [],
      size: 24
    },
    ...p
  }, A) => {
    const {
      size: L = 24,
      strokeWidth: B = 2,
      absoluteStrokeWidth: q = !1,
      nonScalingStroke: U = !1,
      color: J = "currentColor",
      className: j = ""
    } = C1() ?? {}, F = M1(p), [D, V, it = []] = j1(N, {
      color: o ?? J,
      width: s ?? h ?? L,
      height: u ?? h ?? L,
      strokeWidth: d ?? B,
      absoluteStrokeWidth: m ?? q,
      nonScalingStroke: g ?? U,
      className: Nr(j, _),
      hasA11yProp: F,
      attributes: p
    });
    return K.createElement(
      D,
      {
        ref: A,
        ...V
      },
      [
        ...it.map(([Z, at]) => K.createElement(Z, at)),
        ...Array.isArray(T) ? T : [T]
      ]
    );
  }
);
function Me(o, h = [], s = []) {
  const u = typeof o == "string" ? z1(o, h, s) : o, d = K.forwardRef(
    ({ className: m, ...g }, _) => K.createElement(D1, {
      ref: _,
      icon: u,
      className: m,
      ...g
    })
  );
  return u.name && (d.displayName = O1(u.name)), d;
}
const Ug = {
  name: "ban",
  size: 24,
  node: [
    ["circle", { cx: "12", cy: "12", r: "10", key: "1mglay" }],
    ["path", { d: "M4.929 4.929 19.07 19.071", key: "196cmz" }]
  ]
};
Ug.node;
const R1 = Me(Ug), Hg = {
  name: "check",
  size: 24,
  node: [["path", { d: "M20 6 9 17l-5-5", key: "1gmf2c" }]]
};
Hg.node;
const U1 = Me(Hg), wg = {
  name: "chevron-down",
  size: 24,
  node: [["path", { d: "m6 9 6 6 6-6", key: "qrunsl" }]]
};
wg.node;
const H1 = Me(wg), qg = {
  name: "download",
  size: 24,
  node: [
    ["path", { d: "M12 15V3", key: "m9g1x1" }],
    ["path", { d: "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4", key: "ih7n3h" }],
    ["path", { d: "m7 10 5 5 5-5", key: "brsn70" }]
  ]
};
qg.node;
const Er = Me(qg), Bg = {
  name: "image",
  size: 24,
  node: [
    ["rect", { width: "18", height: "18", x: "3", y: "3", rx: "2", ry: "2", key: "1m3agn" }],
    ["circle", { cx: "9", cy: "9", r: "2", key: "af1f0g" }],
    ["path", { d: "m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21", key: "1xmnt7" }]
  ]
};
Bg.node;
const Jn = Me(Bg), Lg = {
  name: "layers",
  size: 24,
  node: [
    [
      "path",
      {
        d: "M12.83 2.18a2 2 0 0 0-1.66 0L2.6 6.08a1 1 0 0 0 0 1.83l8.58 3.91a2 2 0 0 0 1.66 0l8.58-3.9a1 1 0 0 0 0-1.83z",
        key: "zw3jo"
      }
    ],
    [
      "path",
      {
        d: "M2 12a1 1 0 0 0 .58.91l8.6 3.91a2 2 0 0 0 1.65 0l8.58-3.9A1 1 0 0 0 22 12",
        key: "1wduqc"
      }
    ],
    [
      "path",
      {
        d: "M2 17a1 1 0 0 0 .58.91l8.6 3.91a2 2 0 0 0 1.65 0l8.58-3.9A1 1 0 0 0 22 17",
        key: "kqbvx6"
      }
    ]
  ],
  aliases: ["layers-3"]
};
Lg.node;
const Ii = Me(Lg), Gg = {
  name: "message-square",
  size: 24,
  node: [
    [
      "path",
      {
        d: "M22 17a2 2 0 0 1-2 2H6.828a2 2 0 0 0-1.414.586l-2.202 2.202A.71.71 0 0 1 2 21.286V5a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2z",
        key: "18887p"
      }
    ]
  ]
};
Gg.node;
const bg = Me(Gg), Yg = {
  name: "refresh-cw",
  size: 24,
  node: [
    ["path", { d: "M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8", key: "v9h5vc" }],
    ["path", { d: "M21 3v5h-5", key: "1q7to0" }],
    ["path", { d: "M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16", key: "3uifl3" }],
    ["path", { d: "M8 16H3v5", key: "1cv678" }]
  ]
};
Yg.node;
const jr = Me(Yg), Vg = {
  name: "search",
  size: 24,
  node: [
    ["path", { d: "m21 21-4.34-4.34", key: "14j7rj" }],
    ["circle", { cx: "11", cy: "11", r: "8", key: "4ej97u" }]
  ]
};
Vg.node;
const w1 = Me(Vg), Qg = {
  name: "sparkles",
  size: 24,
  node: [
    [
      "path",
      {
        d: "M11.017 2.814a1 1 0 0 1 1.966 0l1.051 5.558a2 2 0 0 0 1.594 1.594l5.558 1.051a1 1 0 0 1 0 1.966l-5.558 1.051a2 2 0 0 0-1.594 1.594l-1.051 5.558a1 1 0 0 1-1.966 0l-1.051-5.558a2 2 0 0 0-1.594-1.594l-5.558-1.051a1 1 0 0 1 0-1.966l5.558-1.051a2 2 0 0 0 1.594-1.594z",
        key: "1s2grr"
      }
    ],
    ["path", { d: "M20 2v4", key: "1rf3ol" }],
    ["path", { d: "M22 4h-4", key: "gwowj6" }],
    ["circle", { cx: "4", cy: "20", r: "2", key: "6kqj1y" }]
  ],
  aliases: ["stars"]
};
Qg.node;
const _g = Me(Qg), Xg = {
  name: "star",
  size: 24,
  node: [
    [
      "path",
      {
        d: "M11.525 2.295a.53.53 0 0 1 .95 0l2.31 4.679a2.12 2.12 0 0 0 1.595 1.16l5.166.756a.53.53 0 0 1 .294.904l-3.736 3.638a2.12 2.12 0 0 0-.611 1.878l.882 5.14a.53.53 0 0 1-.771.56l-4.618-2.428a2.12 2.12 0 0 0-1.973 0L6.396 21.01a.53.53 0 0 1-.77-.56l.881-5.139a2.12 2.12 0 0 0-.611-1.879L2.16 9.795a.53.53 0 0 1 .294-.906l5.165-.755a2.12 2.12 0 0 0 1.597-1.16z",
        key: "1ijqcx"
      }
    ]
  ]
};
Xg.node;
const Eg = Me(Xg), Zg = {
  name: "trash",
  size: 24,
  node: [
    ["path", { d: "M10 11v6", key: "nco0om" }],
    ["path", { d: "M14 11v6", key: "outv1u" }],
    ["path", { d: "M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6", key: "miytrc" }],
    ["path", { d: "M3 6h18", key: "d0wm0j" }],
    ["path", { d: "M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2", key: "e791ji" }]
  ],
  aliases: ["trash-2"]
};
Zg.node;
const q1 = Me(Zg), Kg = {
  name: "triangle-exclamation-point",
  size: 24,
  node: [
    [
      "path",
      {
        d: "m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3",
        key: "wmoenq"
      }
    ],
    ["path", { d: "M12 9v4", key: "juzpu7" }],
    ["path", { d: "M12 17h.01", key: "p32p05" }]
  ],
  aliases: ["alert-triangle", "triangle-alert"]
};
Kg.node;
const Mr = Me(Kg), Jg = {
  name: "x",
  size: 24,
  node: [
    ["path", { d: "M18 6 6 18", key: "1bl5f8" }],
    ["path", { d: "m6 6 12 12", key: "d8bk6v" }]
  ]
};
Jg.node;
const Rr = Me(Jg), xg = {
  imagesGenerated: "images://generated",
  imagesJob: "images://job"
}, zg = (o) => {
  let h;
  const s = /* @__PURE__ */ new Set(), u = (R, N) => {
    const p = typeof R == "function" ? R(h) : R;
    if (!Object.is(p, h)) {
      const A = h;
      h = N ?? (typeof p != "object" || p === null) ? p : Object.assign({}, h, p), s.forEach((L) => L(h, A));
    }
  }, d = () => h, _ = { setState: u, getState: d, getInitialState: () => T, subscribe: (R) => (s.add(R), () => s.delete(R)) }, T = h = o(u, d, _);
  return _;
}, B1 = ((o) => o ? zg(o) : zg), L1 = (o) => o;
function G1(o, h = L1) {
  const s = pr.useSyncExternalStore(
    o.subscribe,
    pr.useCallback(() => h(o.getState()), [o, h]),
    () => h(o.getInitialState())
  );
  return pr.useDebugValue(s), s;
}
const Y1 = (o) => {
  const h = B1(o), s = (u) => G1(h, u);
  return Object.assign(s, h), s;
}, Ur = ((o) => Y1), Rs = Ur()(() => ({
  locale: "fr",
  messages: { fr: {}, en: {} },
  setView: () => {
  },
  attachFile: async () => {
  },
  selectedProviderId: null,
  selectedModel: null,
  settings: void 0
}));
let kg = { fr: {}, en: {} };
function Tg(o) {
  kg = o.messages, Rs.setState({
    locale: o.locale,
    messages: o.messages,
    setView: o.setView,
    attachFile: o.attachFile,
    selectedProviderId: o.selectedProviderId,
    selectedModel: o.selectedModel,
    settings: o.settings
  });
}
function V1() {
  return kg;
}
function Ar(o) {
  return Rs(o);
}
function Wi(o) {
  return Rs(o);
}
function Q1() {
  const o = Rs((h) => h.settings);
  if (!o)
    throw new Error("Contexte de réglages du plugin manquant.");
  return o;
}
function zl() {
  return _1();
}
function Le(o) {
  return typeof o == "string" ? o : o instanceof Error ? o.message : String(o);
}
const X1 = 100;
function Z1(o, h, s, u) {
  const [d, m] = K.useState(0);
  return K.useLayoutEffect(() => {
    if (!s) return;
    function g() {
      const T = o.current, R = h.current;
      if (!T || !R) return;
      const N = Math.max(
        0,
        Math.round(
          R.getBoundingClientRect().top - T.getBoundingClientRect().top + T.scrollTop
        )
      );
      m((p) => p === N ? p : N);
    }
    g();
    const _ = typeof ResizeObserver < "u" ? new ResizeObserver(g) : null;
    return o.current && (_ == null || _.observe(o.current)), h.current && (_ == null || _.observe(h.current)), window.addEventListener("resize", g), () => {
      _ == null || _.disconnect(), window.removeEventListener("resize", g);
    };
  }, [s, o, h, u]), s ? d : 0;
}
const Ds = [
  {
    id: "comfyui",
    cloud: !1,
    baseUrl: "http://127.0.0.1:8188",
    model: "sd_xl_base_1.0.safetensors"
  },
  { id: "a1111", cloud: !1, baseUrl: "http://127.0.0.1:7860", model: "" },
  {
    id: "openai",
    cloud: !0,
    baseUrl: "https://api.openai.com",
    model: "gpt-image-1"
  },
  {
    id: "gemini",
    cloud: !0,
    baseUrl: "https://generativelanguage.googleapis.com",
    model: "imagen-3.0-generate-002"
  },
  {
    id: "openrouter",
    cloud: !0,
    baseUrl: "https://openrouter.ai/api/v1",
    model: "google/gemini-nano-banana-3"
  }
];
function In(o, h) {
  return h.filter((s) => {
    const u = s.provider.baseUrl.toLowerCase(), d = s.provider.id.toLowerCase() === "openrouter" || u.includes("openrouter.ai");
    return o === "openrouter" ? s.provider.protocol === "openai" && d : o === "openai" ? s.provider.protocol === "openai" && !d : o === "gemini" ? s.provider.protocol === "google" : !1;
  });
}
const Og = 256, Ng = 2048, xr = 64, jg = [512, 768, 1024, 1280, 1536];
function Tl(o) {
  return Ds.find((h) => h.id === o) ?? Ds[0];
}
function Xl(o) {
  return Tl(o).cloud;
}
function Mg(o) {
  if (!Number.isFinite(o)) return 1024;
  const h = Math.min(Ng, Math.max(Og, Math.round(o))), s = Math.round((h + xr / 2) / xr) * xr;
  return Math.min(Ng, Math.max(Og, s));
}
function K1(o) {
  return o >= 1e6 ? `${(o / 1e6).toFixed(1)} Mo` : o >= 1e3 ? `${Math.round(o / 1e3)} Ko` : `${o} o`;
}
function J1(o, h) {
  try {
    return new Date(o).toLocaleString(h === "fr" ? "fr-FR" : "en-US", {
      day: "2-digit",
      month: "short",
      hour: "2-digit",
      minute: "2-digit"
    });
  } catch {
    return new Date(o).toLocaleDateString();
  }
}
function k1(o, h) {
  return !h || h === "all" ? o : o.filter((s) => s.provider === h);
}
function Cr(o, h) {
  let s = "", u = !1;
  const d = o.normalize("NFD").replace(/[\u0300-\u036f]/g, "");
  for (const g of d)
    /^[A-Za-z0-9]$/.test(g) ? (s += g.toLowerCase(), u = !1) : !u && s.length > 0 && (s += "-", u = !0);
  return s.replace(/^-+|-+$/g, "").slice(0, 48).replace(/-+$/g, "") || h;
}
function Ig(o) {
  return Cr(o, "image");
}
function I1(o, h, s = !1) {
  const u = h === "jpeg" ? "jpg" : "png", d = Cr(o.platform ?? "generic", "generic"), m = Cr(o.presetId ?? "generic", "generic"), g = o.prompt.trim() ? o.prompt : o.promptUsed ?? "", _ = Ig(g);
  return `${d}-${m}-${_}${s ? "-guides" : ""}.${u}`;
}
function W1() {
  const o = Tl("comfyui");
  return {
    provider: o.id,
    model: o.model,
    baseUrl: "",
    providerId: "",
    cloudEnabled: !1
  };
}
function F1() {
  const [o, h] = K.useState(W1), [s, u] = K.useState(() => !zl()), [d, m] = K.useState([]), [g, _] = K.useState([]), [T, R] = K.useState(() => zl()), [N, p] = K.useState(null), [A, L] = K.useState(null), B = K.useRef(0), q = K.useRef(Promise.resolve()), U = K.useRef(!1);
  K.useEffect(() => {
    if (!zl()) return;
    let rt = !1;
    return (async () => {
      try {
        const [Q, $] = await Promise.all([
          Jt("get_settings").catch(() => null),
          Jt("list_providers").catch(() => null)
        ]);
        if (rt) return;
        const Y = Q && typeof Q == "object" ? Q : {}, I = Tl(Y["images.provider"] ?? "comfyui"), P = Array.isArray($) ? $ : [];
        let yt = typeof Y["images.providerId"] == "string" ? Y["images.providerId"] : "";
        if (Xl(I.id) && !yt.trim()) {
          const mt = In(I.id, P), ue = mt.find((_e) => _e.provider.enabled && _e.hasKey) ?? mt[0];
          yt = (ue == null ? void 0 : ue.provider.id) ?? "", yt && Jt("set_setting", {
            key: "images.providerId",
            value: yt
          }).catch(() => {
          });
        }
        m(P), h({
          provider: I.id,
          model: typeof Y["images.model"] == "string" && Y["images.model"].trim() ? Y["images.model"] : I.model,
          baseUrl: typeof Y["images.baseUrl"] == "string" ? Y["images.baseUrl"] : "",
          providerId: yt,
          cloudEnabled: Y["images.cloudEnabled"] === "true"
        });
      } finally {
        rt || u(!0);
      }
    })(), () => {
      rt = !0;
    };
  }, []);
  const J = K.useCallback((rt) => {
    const Q = async () => {
      try {
        await Promise.all(
          Object.entries(rt).map(([$, Y]) => Jt("set_setting", { key: $, value: Y }))
        ), U.current = !1, L(null);
      } catch ($) {
        U.current = !0, L(Le($));
      }
    };
    q.current = q.current.then(Q, Q);
  }, []), j = K.useCallback(
    async (rt, Q, $) => {
      if (!zl()) return;
      if (Xl(rt) && !$.trim()) {
        B.current += 1, _([]), p(null), R(!1);
        return;
      }
      const Y = ++B.current;
      R(!0), p(null);
      try {
        const I = await Jt("images_models", {
          provider: rt,
          baseUrl: Q,
          providerId: $
        });
        if (Y !== B.current) return;
        const P = Array.isArray(I == null ? void 0 : I.models) ? [...I.models] : [];
        P.sort(
          (yt, mt) => (yt.name || yt.id).localeCompare(mt.name || mt.id, void 0, {
            sensitivity: "base"
          })
        ), _(P), p((I == null ? void 0 : I.error) ?? null);
      } catch (I) {
        if (Y !== B.current) return;
        _([]), p(Le(I));
      } finally {
        Y === B.current && R(!1);
      }
    },
    []
  ), F = o.provider, D = o.baseUrl, V = o.providerId;
  K.useEffect(() => {
    if (!s || !zl()) return;
    if (Xl(F) && !V.trim()) {
      B.current += 1, _([]), p(null), R(!1);
      return;
    }
    R(!0), p(null);
    const rt = window.setTimeout(() => {
      j(F, D, V);
    }, 250);
    return () => window.clearTimeout(rt);
  }, [s, F, D, V, j]);
  const it = K.useMemo(
    () => In(F, d),
    [F, d]
  ), Z = K.useCallback(
    (rt) => {
      const Q = Tl(rt), $ = In(Q.id, d), Y = $.find((mt) => mt.provider.enabled && mt.hasKey) ?? $[0], I = Q.cloud ? (Y == null ? void 0 : Y.provider.id) ?? "" : "", P = Q.cloud ? o.cloudEnabled : !1, yt = {
        provider: Q.id,
        model: Q.model,
        baseUrl: "",
        providerId: I,
        cloudEnabled: P
      };
      h(yt), _([]), p(null), J({
        "images.provider": Q.id,
        "images.baseUrl": "",
        "images.model": Q.model,
        "images.cloudEnabled": P ? "true" : "false",
        "images.providerId": I
      });
    },
    [o.cloudEnabled, J, d]
  ), at = K.useCallback(
    (rt) => {
      h((Q) => ({ ...Q, model: rt })), J({ "images.model": rt });
    },
    [J]
  ), Mt = K.useCallback(
    (rt) => {
      h((Q) => ({ ...Q, providerId: rt })), _([]), p(null), J({ "images.providerId": rt });
    },
    [J]
  ), ft = K.useCallback(
    (rt) => {
      h((Q) => ({ ...Q, cloudEnabled: rt })), J({ "images.cloudEnabled": rt ? "true" : "false" });
    },
    [J]
  ), Ct = K.useCallback(async () => {
    await j(o.provider, o.baseUrl, o.providerId);
  }, [o.baseUrl, o.provider, o.providerId, j]), ct = K.useCallback(async () => (await q.current, !U.current), []);
  return {
    config: o,
    loaded: s,
    models: g,
    modelsLoading: T,
    modelsError: N,
    configError: A,
    cloudProviders: it,
    providerInfo: Tl(o.provider),
    changeProvider: Z,
    changeModel: at,
    changeCloudProvider: Mt,
    setCloudEnabled: ft,
    refreshModels: Ct,
    waitForWrites: ct
  };
}
const $1 = [
  {
    id: "instagram-post",
    platform: "instagram",
    label_key: "social.preset.instagramPost",
    width: 1080,
    height: 1080,
    ratio: "1:1",
    usage_key: "social.usage.instagramPost",
    default_strategy: "derive"
  },
  {
    id: "instagram-portrait",
    platform: "instagram",
    label_key: "social.preset.instagramPortrait",
    width: 1080,
    height: 1350,
    ratio: "4:5",
    usage_key: "social.usage.instagramPortrait",
    default_strategy: "derive"
  },
  {
    id: "instagram-story",
    platform: "instagram",
    label_key: "social.preset.instagramStory",
    width: 1080,
    height: 1920,
    ratio: "9:16",
    safe_area: {
      x: 0,
      y: 250,
      width: 1080,
      height: 1420
    },
    usage_key: "social.usage.instagramStory",
    default_strategy: "regenerate"
  },
  {
    id: "tiktok-poster",
    platform: "tiktok",
    label_key: "social.preset.tiktokPoster",
    width: 1080,
    height: 1920,
    ratio: "9:16",
    safe_area: {
      x: 0,
      y: 130,
      width: 1080,
      height: 1406
    },
    usage_key: "social.usage.tiktokPoster",
    default_strategy: "regenerate"
  },
  {
    id: "youtube-thumbnail",
    platform: "youtube",
    label_key: "social.preset.youtubeThumbnail",
    width: 1280,
    height: 720,
    ratio: "16:9",
    usage_key: "social.usage.youtubeThumbnail",
    default_strategy: "derive"
  },
  {
    id: "youtube-banner",
    platform: "youtube",
    label_key: "social.preset.youtubeBanner",
    width: 2560,
    height: 1440,
    ratio: "16:9",
    safe_area: {
      x: 507,
      y: 508,
      width: 1546,
      height: 423
    },
    usage_key: "social.usage.youtubeBanner",
    default_strategy: "regenerate"
  },
  {
    id: "youtube-short",
    platform: "youtube",
    label_key: "social.preset.youtubeShort",
    width: 1080,
    height: 1920,
    ratio: "9:16",
    usage_key: "social.usage.youtubeShort",
    default_strategy: "regenerate"
  },
  {
    id: "x-post",
    platform: "x",
    label_key: "social.preset.xPost",
    width: 1600,
    height: 900,
    ratio: "16:9",
    usage_key: "social.usage.xPost",
    default_strategy: "derive"
  },
  {
    id: "x-header",
    platform: "x",
    label_key: "social.preset.xHeader",
    width: 1500,
    height: 500,
    ratio: "3:1",
    safe_area: {
      x: 0,
      y: 75,
      width: 1500,
      height: 350
    },
    usage_key: "social.usage.xHeader",
    default_strategy: "regenerate"
  },
  {
    id: "x-profile",
    platform: "x",
    label_key: "social.preset.xProfile",
    width: 400,
    height: 400,
    ratio: "1:1",
    usage_key: "social.usage.xProfile",
    default_strategy: "derive"
  },
  {
    id: "linkedin-post",
    platform: "linkedin",
    label_key: "social.preset.linkedinPost",
    width: 1200,
    height: 1200,
    ratio: "1:1",
    usage_key: "social.usage.linkedinPost",
    default_strategy: "derive"
  },
  {
    id: "linkedin-link",
    platform: "linkedin",
    label_key: "social.preset.linkedinLink",
    width: 1200,
    height: 627,
    ratio: "400:209",
    usage_key: "social.usage.linkedinLink",
    default_strategy: "derive"
  },
  {
    id: "linkedin-cover",
    platform: "linkedin",
    label_key: "social.preset.linkedinCover",
    width: 1584,
    height: 396,
    ratio: "4:1",
    usage_key: "social.usage.linkedinCover",
    default_strategy: "regenerate"
  },
  {
    id: "facebook-post",
    platform: "facebook",
    label_key: "social.preset.facebookPost",
    width: 1200,
    height: 630,
    ratio: "40:21",
    usage_key: "social.usage.facebookPost",
    default_strategy: "derive"
  },
  {
    id: "facebook-cover",
    platform: "facebook",
    label_key: "social.preset.facebookCover",
    width: 851,
    height: 315,
    ratio: "851:315",
    usage_key: "social.usage.facebookCover",
    default_strategy: "regenerate"
  },
  {
    id: "facebook-story",
    platform: "facebook",
    label_key: "social.preset.facebookStory",
    width: 1080,
    height: 1920,
    ratio: "9:16",
    usage_key: "social.usage.facebookStory",
    default_strategy: "regenerate"
  },
  {
    id: "pinterest-pin",
    platform: "pinterest",
    label_key: "social.preset.pinterestPin",
    width: 1e3,
    height: 1500,
    ratio: "2:3",
    usage_key: "social.usage.pinterestPin",
    default_strategy: "derive"
  },
  {
    id: "threads-post",
    platform: "threads",
    label_key: "social.preset.threadsPost",
    width: 1080,
    height: 1350,
    ratio: "4:5",
    usage_key: "social.usage.threadsPost",
    default_strategy: "derive"
  },
  {
    id: "square-512",
    platform: "generic",
    label_key: "social.preset.square512",
    width: 512,
    height: 512,
    ratio: "1:1",
    usage_key: "social.usage.square",
    default_strategy: "derive"
  },
  {
    id: "square-768",
    platform: "generic",
    label_key: "social.preset.square768",
    width: 768,
    height: 768,
    ratio: "1:1",
    usage_key: "social.usage.square",
    default_strategy: "derive"
  },
  {
    id: "square-1024",
    platform: "generic",
    label_key: "social.preset.square1024",
    width: 1024,
    height: 1024,
    ratio: "1:1",
    usage_key: "social.usage.square",
    default_strategy: "derive"
  },
  {
    id: "square-1280",
    platform: "generic",
    label_key: "social.preset.square1280",
    width: 1280,
    height: 1280,
    ratio: "1:1",
    usage_key: "social.usage.square",
    default_strategy: "derive"
  },
  {
    id: "square-1536",
    platform: "generic",
    label_key: "social.preset.square1536",
    width: 1536,
    height: 1536,
    ratio: "1:1",
    usage_key: "social.usage.square",
    default_strategy: "derive"
  },
  {
    id: "custom",
    platform: "generic",
    label_key: "social.preset.custom",
    width: 1024,
    height: 1024,
    ratio: "1:1",
    usage_key: "social.usage.custom",
    default_strategy: "derive",
    customizable: !0,
    custom_bounds: {
      min: 128,
      max: 4096
    }
  }
], Hr = $1, P1 = [
  "instagram",
  "tiktok",
  "youtube",
  "x",
  "linkedin",
  "facebook",
  "pinterest",
  "threads",
  "generic"
], Fi = "custom", Wg = "square-1024";
function $e(o) {
  return Hr.find((h) => h.id === o);
}
function $i(o) {
  return $e(o) ?? $e(Wg) ?? Hr[0];
}
function Wn(o) {
  const h = $e(o) ?? $e(Fi);
  return (h == null ? void 0 : h.custom_bounds) ?? { min: 128, max: 4096 };
}
function kn(o, h = 1024, s = Wn(Fi)) {
  return Number.isFinite(o) ? Math.min(s.max, Math.max(s.min, Math.round(o))) : h;
}
function As(o, h = 1024, s = 1024) {
  const u = $i(o);
  if (u.customizable) {
    const d = Wn(u.id);
    return {
      preset: u,
      width: kn(h, u.width, d),
      height: kn(s, u.height, d)
    };
  }
  return { preset: u, width: u.width, height: u.height };
}
function Fg() {
  return P1.map((o) => ({
    platform: o,
    presets: Hr.filter((h) => h.platform === o)
  })).filter((o) => o.presets.length > 0);
}
function tp(o) {
  return [
    o.id,
    o.platform,
    o.label_key,
    o.usage_key,
    `${o.width}x${o.height}`,
    `${o.width}×${o.height}`,
    o.ratio
  ].join(" ").toLowerCase();
}
function ep(o, h) {
  let s;
  try {
    s = o();
  } catch {
    return;
  }
  return {
    getItem: (d) => {
      var m;
      const g = (T) => T === null ? null : JSON.parse(T, void 0), _ = (m = s.getItem(d)) != null ? m : null;
      return wr(_) ? _.then(g) : g(_);
    },
    setItem: (d, m) => s.setItem(d, JSON.stringify(m, void 0)),
    removeItem: (d) => s.removeItem(d)
  };
}
const wr = (o) => typeof (o == null ? void 0 : o.then) == "function", lp = (o) => ({
  then(h) {
    return h ? qr(h)(o) : this;
  }
}), qr = (o) => (h) => {
  try {
    const s = o(h);
    return wr(s) ? s : lp(s);
  } catch (s) {
    return {
      then(u, d) {
        return d ? qr(d)(s) : this;
      }
    };
  }
}, ap = (o, h) => (s, u, d) => {
  let m = {
    storage: ep(() => window.localStorage),
    partialize: (U) => U,
    version: 0,
    merge: (U, J) => ({
      ...J,
      ...U
    }),
    ...h
  }, g = !1, _ = 0;
  const T = /* @__PURE__ */ new Set(), R = /* @__PURE__ */ new Set();
  let N = m.storage;
  if (!N)
    return o(
      (...U) => {
        console.warn(
          `[zustand persist middleware] Unable to update item '${m.name}', the given storage is currently unavailable.`
        ), s(...U);
      },
      u,
      d
    );
  const p = () => {
    const U = m.partialize({ ...u() });
    return N.setItem(m.name, {
      state: U,
      version: m.version
    });
  }, A = d.setState;
  d.setState = (...U) => (A(...U), p());
  const L = o(
    (...U) => (s(...U), p()),
    u,
    d
  );
  d.getInitialState = () => L;
  let B;
  const q = () => {
    var U, J;
    if (!N) return;
    const j = ++_;
    g = !1, T.forEach((D) => {
      var V;
      return D((V = u()) != null ? V : L);
    });
    const F = ((J = m.onRehydrateStorage) == null ? void 0 : J.call(m, (U = u()) != null ? U : L)) || void 0;
    return qr(N.getItem.bind(N))(m.name).then((D) => {
      if (D)
        if (typeof D.version == "number" && D.version !== m.version) {
          if (m.migrate) {
            const V = m.migrate(
              D.state,
              D.version
            );
            return wr(V) ? V.then((it) => [!0, it]) : [!0, V];
          }
          console.error(
            "State loaded from storage couldn't be migrated since no migrate function was provided"
          );
        } else
          return [!1, D.state];
      return [!1, void 0];
    }).then((D) => {
      var V;
      if (j !== _)
        return;
      const [it, Z] = D;
      if (B = m.merge(
        Z,
        (V = u()) != null ? V : L
      ), s(B, !0), it)
        return p();
    }).then(() => {
      j === _ && (F == null || F(u(), void 0), B = u(), g = !0, R.forEach((D) => D(B)));
    }).then(
      () => {
      },
      (D) => {
        j === _ && (F == null || F(void 0, D));
      }
    );
  };
  return d.persist = {
    setOptions: (U) => {
      ("name" in U && U.name !== m.name || U.storage && U.storage !== N) && ++_, m = {
        ...m,
        ...U
      }, U.storage && (N = U.storage);
    },
    clearStorage: () => {
      ++_, N == null || N.removeItem(m.name);
    },
    getOptions: () => m,
    rehydrate: () => {
      try {
        return Promise.resolve(q());
      } catch (U) {
        return Promise.reject(U);
      }
    },
    hasHydrated: () => g,
    onHydrate: (U) => (T.add(U), () => {
      T.delete(U);
    }),
    onFinishHydration: (U) => (R.add(U), () => {
      R.delete(U);
    })
  }, m.skipHydration || q(), B || L;
}, np = ap, ip = 3;
function up(o, h) {
  return [h, ...o.filter((s) => s !== h)].slice(0, ip);
}
const Yt = Ur()(
  np(
    (o, h) => ({
      selectedPresetId: Wg,
      recentPresetIds: [],
      customWidth: 1024,
      customHeight: 1024,
      anchor: "center",
      enrichPrompt: !1,
      showGuides: !1,
      exportFormat: "png",
      exportQuality: 90,
      declinePresetIds: [],
      declineStrategies: {},
      selectPreset: (s) => {
        const u = $e(s);
        u && o((d) => ({
          selectedPresetId: u.id,
          recentPresetIds: up(d.recentPresetIds, u.id),
          customWidth: u.customizable ? kn(d.customWidth, u.width, Wn(u.id)) : d.customWidth,
          customHeight: u.customizable ? kn(d.customHeight, u.height, Wn(u.id)) : d.customHeight
        }));
      },
      setCustomDimensions: (s, u) => {
        const d = Wn(Fi), m = h().selectedPresetId;
        o((g) => {
          var _;
          return {
            customWidth: kn(s, g.customWidth, d),
            customHeight: kn(u, g.customHeight, d),
            selectedPresetId: ((_ = $e(m)) == null ? void 0 : _.customizable) === !0 ? m : Fi
          };
        });
      },
      setAnchor: (s) => o({ anchor: s }),
      setEnrichPrompt: (s) => o({ enrichPrompt: s }),
      setShowGuides: (s) => o({ showGuides: s }),
      setExportFormat: (s) => o({ exportFormat: s }),
      setExportQuality: (s) => {
        Number.isFinite(s) && o({ exportQuality: Math.min(100, Math.max(10, Math.round(s))) });
      },
      toggleDeclinePreset: (s) => {
        const u = $e(s);
        !u || u.customizable || o((d) => {
          if (d.declinePresetIds.includes(s)) {
            const m = Object.fromEntries(
              Object.entries(d.declineStrategies).filter(([g]) => g !== s)
            );
            return {
              declinePresetIds: d.declinePresetIds.filter((g) => g !== s),
              declineStrategies: m
            };
          }
          return {
            declinePresetIds: [...d.declinePresetIds, s],
            declineStrategies: {
              ...d.declineStrategies,
              [s]: d.declineStrategies[s] ?? u.default_strategy
            }
          };
        });
      },
      setDeclineStrategy: (s, u) => {
        !$e(s) || !h().declinePresetIds.includes(s) || o((m) => ({
          declineStrategies: { ...m.declineStrategies, [s]: u }
        }));
      },
      clearDecline: () => o({ declinePresetIds: [], declineStrategies: {} })
    }),
    {
      name: "glm-desktop/gallery",
      version: 1,
      partialize: (o) => ({
        selectedPresetId: o.selectedPresetId,
        recentPresetIds: o.recentPresetIds,
        customWidth: o.customWidth,
        customHeight: o.customHeight,
        anchor: o.anchor,
        enrichPrompt: o.enrichPrompt,
        showGuides: o.showGuides,
        exportFormat: o.exportFormat,
        exportQuality: o.exportQuality
      })
    }
  )
), $g = /* @__PURE__ */ new Set(["queued", "running", "interrupted"]);
function sp(o) {
  return $g.has(o.job.status);
}
function Ag(o) {
  return [...o].sort(
    (h, s) => s.job.createdAt - h.job.createdAt || s.job.id.localeCompare(h.job.id)
  );
}
function cp(o, h, s, u) {
  return {
    job: h(o.job.status) && s === "canceled" ? { ...o.job, status: s, error: u ? null : o.job.error } : o.job,
    items: o.items.map(
      (g) => h(g.status) ? { ...g, status: s, error: null } : g
    )
  };
}
const Ms = Ur()((o) => ({
  jobs: [],
  setJobs: (h) => o({ jobs: Ag(h) }),
  upsertJob: (h) => o((s) => ({
    jobs: Ag([h, ...s.jobs.filter((u) => u.job.id !== h.job.id)])
  })),
  cancelJob: (h) => o((s) => ({
    jobs: s.jobs.map(
      (u) => u.job.id !== h ? u : cp(
        u,
        (d) => d !== "done" && d !== "failed",
        "canceled",
        !0
      )
    )
  })),
  markInterrupted: (h) => o((s) => ({
    jobs: s.jobs.map((u) => {
      if (u.job.id !== h) return u;
      const d = (m) => m === "queued" || m === "running";
      return {
        job: d(u.job.status) ? { ...u.job, status: "interrupted" } : u.job,
        items: u.items.map(
          (m) => d(m.status) ? { ...m, status: "interrupted" } : m
        )
      };
    })
  })),
  clearFinished: () => o((h) => ({
    jobs: h.jobs.filter((s) => $g.has(s.job.status))
  }))
}));
function op({ t: o, disabled: h = !1 }) {
  const s = Yt((D) => D.selectedPresetId), u = Yt((D) => D.recentPresetIds), d = Yt((D) => D.customWidth), m = Yt((D) => D.customHeight), g = Yt((D) => D.selectPreset), _ = Yt((D) => D.setCustomDimensions), [T, R] = K.useState(!1), [N, p] = K.useState(""), A = $i(s), L = As(s, d, m), B = Wn(Fi), q = (D) => o(`social.platform.${D.platform}`), U = (D) => o(D.label_key), J = K.useMemo(() => {
    const D = N.trim().toLowerCase();
    return Fg().map((V) => ({
      ...V,
      presets: V.presets.filter((it) => D ? [
        tp(it),
        U(it),
        o(it.usage_key),
        q(it)
      ].join(" ").toLowerCase().includes(D) : !0)
    })).filter((V) => V.presets.length > 0);
  }, [N, o]), j = u.map((D) => $i(D));
  function F(D) {
    g(D.id), D.customizable || (R(!1), p(""));
  }
  return /* @__PURE__ */ f.jsxs("div", { className: "preset-picker", children: [
    /* @__PURE__ */ f.jsxs(
      "button",
      {
        type: "button",
        className: "preset-trigger",
        "aria-haspopup": "dialog",
        "aria-expanded": T,
        disabled: h,
        title: `${q(A)} · ${U(A)} · ${L.width}×${L.height}`,
        onClick: () => R((D) => !D),
        children: [
          /* @__PURE__ */ f.jsxs("span", { className: "sr-only", children: [
            o("images.presetChoose"),
            " "
          ] }),
          /* @__PURE__ */ f.jsx("span", { className: "preset-trigger-ratio", children: A.ratio }),
          /* @__PURE__ */ f.jsxs("span", { className: "preset-trigger-main", children: [
            q(A),
            " · ",
            U(A)
          ] }),
          /* @__PURE__ */ f.jsx(
            H1,
            {
              size: 14,
              strokeWidth: 1.8,
              "aria-hidden": "true",
              className: "preset-trigger-chevron"
            }
          )
        ]
      }
    ),
    T && /* @__PURE__ */ f.jsxs("div", { className: "preset-panel", role: "dialog", "aria-label": o("images.presetDialog"), children: [
      /* @__PURE__ */ f.jsxs("div", { className: "preset-panel-head", children: [
        /* @__PURE__ */ f.jsxs("label", { className: "preset-search", children: [
          /* @__PURE__ */ f.jsx(w1, { size: 14, strokeWidth: 1.6, "aria-hidden": "true" }),
          /* @__PURE__ */ f.jsx(
            "input",
            {
              value: N,
              onChange: (D) => p(D.target.value),
              placeholder: o("images.presetSearch"),
              "aria-label": o("images.presetSearch"),
              autoFocus: !0
            }
          )
        ] }),
        /* @__PURE__ */ f.jsx(
          "button",
          {
            type: "button",
            className: "icon-button",
            "aria-label": o("common.close"),
            onClick: () => {
              R(!1), p("");
            },
            children: /* @__PURE__ */ f.jsx(Rr, { size: 14, strokeWidth: 1.6 })
          }
        )
      ] }),
      j.length > 0 && /* @__PURE__ */ f.jsxs("div", { className: "preset-section", children: [
        /* @__PURE__ */ f.jsx("p", { className: "preset-section-title", children: o("images.presetRecent") }),
        /* @__PURE__ */ f.jsx("div", { className: "preset-recent-row", children: j.map((D) => {
          const V = As(D.id, d, m);
          return /* @__PURE__ */ f.jsxs(
            "button",
            {
              type: "button",
              className: `preset-chip ${D.id === s ? "is-selected" : ""}`,
              onClick: () => F(D),
              "aria-pressed": D.id === s,
              children: [
                q(D),
                " · ",
                U(D),
                /* @__PURE__ */ f.jsxs("span", { children: [
                  V.width,
                  "×",
                  V.height
                ] })
              ]
            },
            D.id
          );
        }) })
      ] }),
      /* @__PURE__ */ f.jsx("div", { className: "preset-groups", children: J.length === 0 ? /* @__PURE__ */ f.jsx("p", { className: "preset-empty", children: o("images.presetNoResults") }) : J.map((D) => /* @__PURE__ */ f.jsxs("div", { className: "preset-group", children: [
        /* @__PURE__ */ f.jsx("p", { className: "preset-section-title", children: o(`social.platform.${D.platform}`) }),
        /* @__PURE__ */ f.jsx("div", { className: "preset-grid", children: D.presets.map((V) => {
          const it = As(V.id, d, m), Z = V.id === s;
          return /* @__PURE__ */ f.jsxs(
            "button",
            {
              type: "button",
              className: `preset-option ${Z ? "is-selected" : ""}`,
              "aria-pressed": Z,
              onClick: () => F(V),
              children: [
                /* @__PURE__ */ f.jsxs("span", { className: "preset-option-head", children: [
                  /* @__PURE__ */ f.jsx("strong", { children: U(V) }),
                  Z && /* @__PURE__ */ f.jsx(U1, { size: 13, strokeWidth: 2, "aria-hidden": "true" })
                ] }),
                /* @__PURE__ */ f.jsxs("span", { className: "preset-option-meta", children: [
                  it.width,
                  "×",
                  it.height,
                  " · ",
                  V.ratio
                ] }),
                /* @__PURE__ */ f.jsx("span", { className: "preset-option-usage", children: o(V.usage_key) }),
                V.safe_area && /* @__PURE__ */ f.jsx("span", { className: "preset-option-safe", children: o("images.presetSafeArea") })
              ]
            },
            V.id
          );
        }) })
      ] }, D.platform)) }),
      A.customizable && /* @__PURE__ */ f.jsxs("div", { className: "preset-custom", children: [
        /* @__PURE__ */ f.jsxs("label", { children: [
          /* @__PURE__ */ f.jsx("span", { children: o("images.presetCustomWidth") }),
          /* @__PURE__ */ f.jsx(
            "input",
            {
              type: "number",
              min: B.min,
              max: B.max,
              value: d,
              "aria-label": o("images.presetCustomWidth"),
              onChange: (D) => _(Number(D.target.value), m)
            }
          )
        ] }),
        /* @__PURE__ */ f.jsxs("label", { children: [
          /* @__PURE__ */ f.jsx("span", { children: o("images.presetCustomHeight") }),
          /* @__PURE__ */ f.jsx(
            "input",
            {
              type: "number",
              min: B.min,
              max: B.max,
              value: m,
              "aria-label": o("images.presetCustomHeight"),
              onChange: (D) => _(d, Number(D.target.value))
            }
          )
        ] }),
        /* @__PURE__ */ f.jsxs("span", { className: "preset-custom-hint", children: [
          B.min,
          "–",
          B.max,
          " px"
        ] })
      ] })
    ] })
  ] });
}
function Cg(o, h) {
  const s = o.trim();
  return s ? s.length > 54 ? `${s.slice(0, 51)}…` : s : h;
}
function rp({
  t: o,
  open: h,
  gallery: s,
  sourceImage: u,
  composerPrompt: d,
  onClose: m,
  onStarted: g
}) {
  const _ = Yt((Q) => Q.declinePresetIds), T = Yt((Q) => Q.declineStrategies), R = Yt((Q) => Q.anchor), N = Yt((Q) => Q.toggleDeclinePreset), p = Yt((Q) => Q.setDeclineStrategy), A = Wi((Q) => Q.selectedProviderId), L = Wi((Q) => Q.selectedModel), [B, q] = K.useState(""), [U, J] = K.useState(!1), [j, F] = K.useState(null), D = K.useMemo(() => !u || s.some((Q) => Q.id === u.id) ? s : [u, ...s], [s, u]);
  K.useEffect(() => {
    h && (q((u == null ? void 0 : u.id) ?? ""), F(null));
  }, [h, u == null ? void 0 : u.id]);
  const V = D.find((Q) => Q.id === B) ?? null, it = V ? V.promptUsed || V.prompt : d.trim(), Z = K.useMemo(
    () => Fg().map((Q) => ({
      ...Q,
      presets: Q.presets.filter(($) => !$.customizable)
    })).filter((Q) => Q.presets.length > 0),
    []
  );
  if (!h) return null;
  const at = (Q) => o(`social.platform.${Q.platform}`), Mt = (Q) => o(Q.label_key), ft = _.map((Q) => $i(Q)), Ct = !V && ft.some(
    (Q) => (T[Q.id] ?? Q.default_strategy) === "derive"
  ), ct = ft.length > 0 && !Ct && !U;
  async function rt() {
    if (ct) {
      J(!0), F(null);
      try {
        const Q = await Jt("images_decline", {
          sourceImageId: (V == null ? void 0 : V.id) ?? null,
          prompt: it,
          items: ft.map(($) => ({
            presetId: $.id,
            strategy: T[$.id] ?? $.default_strategy,
            anchor: R
          })),
          chatProviderId: A ?? "ollama-local",
          chatModel: L ?? ""
        });
        g(Q), m();
      } catch (Q) {
        F(Le(Q));
      } finally {
        J(!1);
      }
    }
  }
  return /* @__PURE__ */ f.jsx(
    "div",
    {
      className: "modal-backdrop",
      role: "dialog",
      "aria-modal": "true",
      "aria-label": o("images.declineTitle"),
      children: /* @__PURE__ */ f.jsxs("div", { className: "modal gallery-detail-modal decline-modal", children: [
        /* @__PURE__ */ f.jsxs("header", { className: "modal-header", children: [
          /* @__PURE__ */ f.jsxs("div", { className: "modal-title", children: [
            /* @__PURE__ */ f.jsx("span", { className: "modal-icon", children: /* @__PURE__ */ f.jsx(Ii, { size: 18, strokeWidth: 1.5 }) }),
            /* @__PURE__ */ f.jsx("h2", { children: o("images.declineTitle") })
          ] }),
          /* @__PURE__ */ f.jsx(
            "button",
            {
              type: "button",
              className: "icon-button",
              onClick: m,
              "aria-label": o("common.close"),
              children: /* @__PURE__ */ f.jsx(Rr, { size: 16, strokeWidth: 1.6 })
            }
          )
        ] }),
        /* @__PURE__ */ f.jsxs("div", { className: "modal-body decline-body", children: [
          /* @__PURE__ */ f.jsx("p", { className: "decline-hint", children: o("images.declineHint") }),
          /* @__PURE__ */ f.jsxs("label", { className: "field decline-source", children: [
            /* @__PURE__ */ f.jsx("span", { children: o("images.declineSource") }),
            /* @__PURE__ */ f.jsxs(
              "select",
              {
                value: B,
                onChange: (Q) => q(Q.target.value),
                "aria-label": o("images.declineSource"),
                disabled: U,
                children: [
                  /* @__PURE__ */ f.jsx("option", { value: "", children: o("images.declineNoSource") }),
                  D.map((Q) => /* @__PURE__ */ f.jsx("option", { value: Q.id, children: Cg(Q.prompt, Q.id.slice(0, 8)) }, Q.id))
                ]
              }
            )
          ] }),
          /* @__PURE__ */ f.jsx("p", { className: "decline-source-preview", children: V ? Cg(it, o("images.noPrompt")) : d.trim() || o("images.declineComposerEmpty") }),
          /* @__PURE__ */ f.jsx("div", { className: "decline-groups", children: Z.map((Q) => /* @__PURE__ */ f.jsxs("fieldset", { className: "decline-group", children: [
            /* @__PURE__ */ f.jsx("legend", { children: o(`social.platform.${Q.platform}`) }),
            /* @__PURE__ */ f.jsx("div", { className: "decline-grid", children: Q.presets.map(($) => {
              const Y = _.includes($.id), I = T[$.id] ?? $.default_strategy;
              return /* @__PURE__ */ f.jsxs(
                "div",
                {
                  className: `decline-option ${Y ? "is-checked" : ""}`,
                  children: [
                    /* @__PURE__ */ f.jsxs("div", { className: "decline-option-label", children: [
                      /* @__PURE__ */ f.jsx(
                        "input",
                        {
                          id: `decline-${$.id}`,
                          type: "checkbox",
                          checked: Y,
                          onChange: () => N($.id),
                          disabled: U,
                          "aria-label": `${Mt($)} ${$.width}×${$.height}`
                        }
                      ),
                      /* @__PURE__ */ f.jsxs("span", { children: [
                        /* @__PURE__ */ f.jsx("strong", { children: Mt($) }),
                        /* @__PURE__ */ f.jsxs("small", { children: [
                          $.width,
                          "×",
                          $.height
                        ] })
                      ] })
                    ] }),
                    Y && /* @__PURE__ */ f.jsxs(
                      "select",
                      {
                        value: I,
                        onChange: (P) => p($.id, P.target.value),
                        "aria-label": `${o("images.declineStrategy")} ${at($)} ${Mt($)}`,
                        disabled: U,
                        children: [
                          /* @__PURE__ */ f.jsx("option", { value: "derive", children: o("images.strategy.derive") }),
                          /* @__PURE__ */ f.jsx("option", { value: "regenerate", children: o("images.strategy.regenerate") })
                        ]
                      }
                    )
                  ]
                },
                $.id
              );
            }) })
          ] }, Q.platform)) }),
          Ct && /* @__PURE__ */ f.jsx("p", { className: "decline-warning", role: "status", children: o("images.declineNeedSource") }),
          ft.length === 0 && /* @__PURE__ */ f.jsx("p", { className: "decline-hint", children: o("images.declineEmpty") }),
          j && /* @__PURE__ */ f.jsx("p", { className: "gallery-error", role: "alert", children: j })
        ] }),
        /* @__PURE__ */ f.jsxs("footer", { className: "modal-body gallery-detail-actions", children: [
          /* @__PURE__ */ f.jsx("button", { type: "button", className: "cta-button cta-ghost", onClick: m, disabled: U, children: o("common.cancel") }),
          /* @__PURE__ */ f.jsxs(
            "button",
            {
              type: "button",
              className: "cta-button cta-primary",
              onClick: () => void rt(),
              disabled: !ct,
              children: [
                /* @__PURE__ */ f.jsx(Ii, { size: 14, strokeWidth: 1.6 }),
                o("images.declineSubmit")
              ]
            }
          )
        ] })
      ] })
    }
  );
}
function Pg(o, h, s) {
  var m, g;
  const u = V1();
  let d = ((m = u[o]) == null ? void 0 : m[h]) ?? ((g = u.fr) == null ? void 0 : g[h]) ?? h;
  if (s)
    for (const [_, T] of Object.entries(s))
      d = d.replaceAll(`{${_}}`, String(T));
  return d;
}
const fp = [
  "a[href]",
  "button:not([disabled])",
  "input:not([disabled])",
  "select:not([disabled])",
  "textarea:not([disabled])",
  '[tabindex]:not([tabindex="-1"])'
].join(",");
function dp(o, h) {
  if (o.key !== "Tab" || !h) return;
  const s = Array.from(h.querySelectorAll(fp)).filter(
    (g) => !g.hasAttribute("disabled") && g.getAttribute("aria-hidden") !== "true" && g.tabIndex >= 0
  );
  if (s.length === 0) {
    o.preventDefault();
    return;
  }
  const u = s[0], d = s[s.length - 1], m = document.activeElement;
  if (!h.contains(m)) {
    o.preventDefault(), (o.shiftKey ? d : u).focus();
    return;
  }
  o.shiftKey && m === u ? (o.preventDefault(), d.focus()) : !o.shiftKey && m === d && (o.preventDefault(), u.focus());
}
function hp({
  open: o,
  title: h,
  message: s,
  confirmLabel: u,
  onConfirm: d,
  onCancel: m
}) {
  const g = Ar((N) => N.locale), _ = K.useRef(null), T = K.useRef(null), R = K.useRef(null);
  return K.useEffect(() => {
    var p;
    if (!o) return;
    R.current = document.activeElement, (p = _.current) == null || p.focus();
    const N = (A) => {
      A.key === "Escape" && m();
    };
    return window.addEventListener("keydown", N), () => {
      window.removeEventListener("keydown", N);
      const A = R.current;
      A != null && A.isConnected && A.focus();
    };
  }, [o, m]), o ? /* @__PURE__ */ f.jsx(
    "div",
    {
      className: "modal-backdrop",
      role: "presentation",
      onClick: (N) => {
        N.target === N.currentTarget && m();
      },
      children: /* @__PURE__ */ f.jsxs(
        "div",
        {
          ref: T,
          onKeyDownCapture: (N) => dp(N, T.current),
          className: "modal modal--small",
          role: "alertdialog",
          "aria-modal": "true",
          "aria-labelledby": "confirm-title",
          "aria-describedby": "confirm-message",
          children: [
            /* @__PURE__ */ f.jsx("header", { className: "modal-header", children: /* @__PURE__ */ f.jsxs("div", { className: "modal-title", children: [
              /* @__PURE__ */ f.jsx("span", { className: "modal-icon modal-icon--danger", children: /* @__PURE__ */ f.jsx(Mr, { size: 18, strokeWidth: 1.5 }) }),
              /* @__PURE__ */ f.jsx("h2", { id: "confirm-title", children: h })
            ] }) }),
            /* @__PURE__ */ f.jsxs("div", { className: "modal-body", children: [
              /* @__PURE__ */ f.jsx("p", { className: "modal-text", id: "confirm-message", children: s }),
              /* @__PURE__ */ f.jsxs("div", { className: "modal-actions", children: [
                /* @__PURE__ */ f.jsx("button", { ref: _, type: "button", className: "cta-button", onClick: m, children: Pg(g, "common.cancel") }),
                /* @__PURE__ */ f.jsx("button", { type: "button", className: "cta-button cta-danger", onClick: d, children: u })
              ] })
            ] })
          ]
        }
      )
    }
  ) : null;
}
const mp = [
  "all",
  "comfyui",
  "a1111",
  "openai",
  "gemini",
  "openrouter",
  "imported"
];
function gp() {
  var Ta;
  const o = Ar((y) => y.locale), h = Ar((y) => y.setView), s = Wi((y) => y.attachFile), u = K.useCallback(
    (y, X) => Pg(o, y, X),
    [o]
  ), [d, m] = K.useState([]), [g, _] = K.useState([]), [T, R] = K.useState("all"), [N, p] = K.useState(!0), [A, L] = K.useState(!1), [B, q] = K.useState(null), [U, J] = K.useState(null), [j, F] = K.useState(""), D = Yt((y) => y.selectedPresetId), V = Yt((y) => y.customWidth), it = Yt((y) => y.customHeight), Z = Yt((y) => y.anchor), at = Yt((y) => y.enrichPrompt), Mt = Yt((y) => y.setAnchor), ft = Yt((y) => y.setEnrichPrompt), Ct = Yt((y) => y.showGuides), ct = Yt((y) => y.exportFormat), rt = Yt((y) => y.exportQuality), Q = Yt((y) => y.setShowGuides), $ = Yt((y) => y.setExportFormat), Y = Yt((y) => y.setExportQuality), I = Yt((y) => y.clearDecline), P = Ms((y) => y.jobs), yt = Ms((y) => y.setJobs), mt = Ms((y) => y.upsertJob), ue = Ms((y) => y.cancelJob), _e = Wi((y) => y.selectedProviderId), Ol = Wi((y) => y.selectedModel), {
    config: S,
    loaded: G,
    models: nt,
    modelsLoading: ut,
    modelsError: bt,
    configError: Ot,
    cloudProviders: Nt,
    providerInfo: et,
    changeProvider: dt,
    changeModel: Pe,
    changeCloudProvider: Fn,
    setCloudEnabled: Zl,
    refreshModels: Ge,
    waitForWrites: $t
  } = F1(), pt = $i(D), ee = As(D, V, it), [tl, Ye] = K.useState(null), [Tt, Kl] = K.useState(null), [Jl, ka] = K.useState(!1), [Ia, $n] = K.useState(null), [Pi, ol] = K.useState({}), Ae = K.useCallback(async () => {
    if (!zl()) {
      p(!1);
      return;
    }
    try {
      const [y, X, lt] = await Promise.all([
        Jt("images_list", { provider: null }),
        Jt("images_providers"),
        Jt("images_jobs_list").catch(() => [])
      ]);
      m(y), _(X), Array.isArray(lt) && yt(lt), q(null);
    } catch (y) {
      q(Le(y));
    } finally {
      p(!1);
    }
  }, [yt]);
  K.useEffect(() => {
    Ae();
  }, [Ae]), K.useEffect(() => {
    if (!U) return;
    const y = window.setTimeout(() => J(null), 5e3);
    return () => window.clearTimeout(y);
  }, [U]), K.useEffect(() => {
    if (!zl()) return;
    const y = pg(xg.imagesGenerated, () => {
      Ae();
    }), X = pg(xg.imagesJob, (lt) => {
      var Ee, ll, fl;
      (Ee = lt.payload) != null && Ee.job && mt(lt.payload), (fl = (ll = lt.payload) == null ? void 0 : ll.items) != null && fl.some((Bs) => Bs.status === "done") && Ae();
    });
    return () => {
      y.then((lt) => lt()), X.then((lt) => lt());
    };
  }, [Ae, mt]);
  const el = K.useMemo(() => k1(d, T), [d, T]), Us = K.useMemo(() => {
    const y = mp.filter((lt) => lt !== "all").filter(
      (lt) => lt !== "imported" || g.includes("imported")
    ), X = g.filter((lt) => !y.includes(lt));
    return ["all", ...y, ...X];
  }, [g]), Pn = K.useMemo(() => {
    const y = nt.map((X) => ({
      id: X.id,
      label: X.name && X.name !== X.id ? `${X.name} — ${X.id}` : X.id
    }));
    return S.model && !y.some((X) => X.id === S.model) && y.unshift({ id: S.model, label: S.model }), y;
  }, [nt, S.model]), Wa = K.useMemo(() => {
    const y = Nt.map((X) => ({
      id: X.provider.id,
      label: `${X.provider.name}${X.hasKey ? "" : " (clé absente)"}`
    }));
    return S.providerId && !y.some((X) => X.id === S.providerId) && y.unshift({ id: S.providerId, label: S.providerId }), y;
  }, [Nt, S.providerId]), Fa = B ?? Ot;
  K.useEffect(() => {
    T !== "all" && !g.includes(T) && R("all");
  }, [T, g]);
  async function ti(y) {
    if (y.preventDefault(), !(!j.trim() || A)) {
      L(!0), q(null), J(u("images.generating"));
      try {
        if (!await $t()) return;
        let X = j.trim();
        at && (X = await Jt("images_enhance_prompt", {
          prompt: X,
          presetId: D,
          customWidth: V,
          customHeight: it,
          providerId: _e ?? "ollama-local",
          model: Ol ?? ""
        }));
        const lt = await Jt("images_generate", {
          prompt: j.trim(),
          promptUsed: X,
          presetId: D,
          customWidth: V,
          customHeight: it,
          anchor: Z,
          size: ee.width
        });
        J(u("images.generated", { path: lt.path })), F(""), await Ae();
      } catch (X) {
        q(Le(X)), J(null);
      } finally {
        L(!1);
      }
    }
  }
  async function tu(y) {
    try {
      if (!await s(y.path)) return;
      J(u("images.sentToChat")), h("chat");
    } catch (X) {
      q(Le(X));
    }
  }
  async function eu(y, X = !1) {
    try {
      const lt = I1(y, ct, X), Ee = ct === "jpeg" ? "jpg" : "png", ll = await Sg({
        title: u(X ? "images.exportWithGuides" : "images.exportDialog"),
        defaultPath: lt,
        filters: [
          {
            name: ct === "jpeg" ? "JPEG" : "PNG",
            extensions: [Ee]
          }
        ]
      });
      if (!ll) return;
      const fl = await Jt("images_export", {
        imageId: y.id,
        path: ll,
        format: ct,
        quality: rt,
        guides: X
      });
      J(u("images.exported", { path: fl }));
    } catch (lt) {
      q(Le(lt));
    }
  }
  async function ve(y, X) {
    try {
      const lt = await Sg({
        title: u("images.exportZipDialog"),
        defaultPath: `declinaison-${Ig(X)}.zip`,
        filters: [{ name: "ZIP", extensions: ["zip"] }]
      });
      if (!lt) return;
      const Ee = await Jt("images_export_zip", {
        groupId: y,
        path: lt,
        format: ct,
        quality: rt,
        guides: !1
      });
      J(u("images.exportedZip", { path: Ee }));
    } catch (lt) {
      q(Le(lt));
    }
  }
  async function Hs(y) {
    try {
      await Jt("images_favorite", {
        imageId: y.id,
        favorite: !y.favorite
      }), m(
        (X) => X.map(
          (lt) => lt.id === y.id ? { ...lt, favorite: !lt.favorite } : lt
        )
      );
    } catch (X) {
      q(Le(X));
    }
  }
  async function lu(y) {
    try {
      await Jt("images_delete", { imageId: y.id }), J(u("images.deleted")), m((X) => X.filter((lt) => lt.id !== y.id)), await Ae();
    } catch (X) {
      q(Le(X));
    }
  }
  async function au(y) {
    Kl(y);
  }
  function Ea(y) {
    $n(y), Kl(null), ka(!0);
  }
  async function ws(y) {
    try {
      ue(y), await Jt("images_job_cancel", { jobId: y });
    } catch (X) {
      q(Le(X));
    }
  }
  async function nu(y) {
    try {
      await Jt("images_open", { imageId: y.id });
    } catch (X) {
      q(Le(X));
    }
  }
  function iu(y) {
    const X = y.trim();
    return X.length > 32 ? `${X.slice(0, 29)}…` : X;
  }
  function $a(y) {
    return u(`social.platform.${y}`) ?? y;
  }
  function Nl(y) {
    const X = $e(y);
    return X ? u(X.label_key) : null;
  }
  function se(y) {
    return ["comfyui", "a1111", "openai", "gemini", "openrouter", "imported"].includes(y) ? u(`images.provider.${y}`) : y;
  }
  const Ve = K.useRef(null), Pt = K.useRef(null), [xa, qs] = K.useState(3), jl = el.length > X1;
  K.useEffect(() => {
    if (!jl) return;
    function y() {
      const lt = Pt.current;
      if (!lt) return;
      const Ee = lt.clientWidth || 960;
      qs(Math.max(1, Math.floor((Ee + 16) / 256)));
    }
    y();
    const X = typeof ResizeObserver < "u" ? new ResizeObserver(y) : null;
    return Pt.current && (X == null || X.observe(Pt.current)), window.addEventListener("resize", y), () => {
      X == null || X.disconnect(), window.removeEventListener("resize", y);
    };
  }, [jl]);
  const kl = K.useMemo(() => {
    const y = [];
    for (let X = 0; X < el.length; X += xa)
      y.push(el.slice(X, X + xa));
    return y;
  }, [el, xa]), za = Z1(
    Ve,
    Pt,
    jl,
    `${el.length}:${xa}`
  ), Il = S1({
    enabled: jl,
    count: kl.length,
    getScrollElement: () => Ve.current,
    estimateSize: () => 330,
    overscan: 4,
    scrollMargin: za,
    getItemKey: (y) => {
      var X;
      return ((X = kl[y]) == null ? void 0 : X.map((lt) => lt.id).join("|")) ?? y;
    },
    initialRect: { width: 1200, height: 720 }
  });
  function rl(y) {
    return /* @__PURE__ */ f.jsxs("article", { className: "gallery-card", children: [
      /* @__PURE__ */ f.jsxs("div", { className: "gallery-thumb", children: [
        Pi[y.id] ? /* @__PURE__ */ f.jsx("span", { className: "gallery-thumb-missing", "aria-hidden": "true", children: /* @__PURE__ */ f.jsx(Jn, { size: 24, strokeWidth: 1.3 }) }) : /* @__PURE__ */ f.jsx(
          "img",
          {
            src: vg(y.path),
            alt: y.prompt || u("images.noPrompt"),
            loading: "lazy",
            onError: () => ol((X) => ({
              ...X,
              [y.id]: !0
            }))
          }
        ),
        y.favorite && /* @__PURE__ */ f.jsx("span", { className: "gallery-favorite-badge", "aria-hidden": "true", children: /* @__PURE__ */ f.jsx(Eg, { size: 12, strokeWidth: 2 }) })
      ] }),
      /* @__PURE__ */ f.jsxs("div", { className: "gallery-card-body", children: [
        /* @__PURE__ */ f.jsx("p", { className: "gallery-prompt", title: y.prompt, children: y.prompt || u("images.noPrompt") }),
        /* @__PURE__ */ f.jsxs("div", { className: "gallery-meta", children: [
          /* @__PURE__ */ f.jsx("span", { className: `gallery-provider is-${y.provider}`, children: se(y.provider) }),
          /* @__PURE__ */ f.jsx("span", { children: u("images.dimensions", { width: y.width, height: y.height }) }),
          /* @__PURE__ */ f.jsx("span", { children: K1(y.bytes) }),
          /* @__PURE__ */ f.jsx("span", { children: J1(y.createdAt, o) })
        ] }),
        y.platform && /* @__PURE__ */ f.jsxs("div", { className: "gallery-social-meta", children: [
          /* @__PURE__ */ f.jsx("span", { className: `gallery-provider is-${y.platform}`, children: $a(y.platform) }),
          y.presetId && /* @__PURE__ */ f.jsx("span", { className: "gallery-model", children: Nl(y.presetId) ?? y.presetId })
        ] }),
        y.groupId && /* @__PURE__ */ f.jsxs("div", { className: "gallery-group-meta", children: [
          /* @__PURE__ */ f.jsx(Ii, { size: 11, strokeWidth: 1.6, "aria-hidden": "true" }),
          /* @__PURE__ */ f.jsx("span", { children: u("images.declineGroup") }),
          (() => {
            const X = y.sourceImageId ? d.find((Ee) => Ee.id === y.sourceImageId) : null;
            if (!X) return null;
            const lt = iu(X.prompt || u("images.noPrompt"));
            return /* @__PURE__ */ f.jsx("span", { className: "gallery-group-source", title: X.prompt, children: u("images.declineSourceCommon", { prompt: lt }) });
          })()
        ] }),
        y.model && /* @__PURE__ */ f.jsx("span", { className: "gallery-model", title: y.model, children: u("images.model", { model: y.model }) })
      ] }),
      /* @__PURE__ */ f.jsxs("div", { className: "gallery-actions", children: [
        /* @__PURE__ */ f.jsx(
          "button",
          {
            type: "button",
            className: "icon-button",
            onClick: () => void tu(y),
            title: u("images.sendToChat"),
            "aria-label": u("images.sendToChat"),
            children: /* @__PURE__ */ f.jsx(bg, { size: 15, strokeWidth: 1.5 })
          }
        ),
        /* @__PURE__ */ f.jsx(
          "button",
          {
            type: "button",
            className: "icon-button",
            onClick: () => void eu(y),
            title: u("images.export"),
            "aria-label": u("images.export"),
            children: /* @__PURE__ */ f.jsx(Er, { size: 15, strokeWidth: 1.5 })
          }
        ),
        /* @__PURE__ */ f.jsx(
          "button",
          {
            type: "button",
            className: `icon-button ${y.favorite ? "is-favorite" : ""}`,
            onClick: () => void Hs(y),
            title: u(y.favorite ? "images.unfavorite" : "images.favorite"),
            "aria-label": u(y.favorite ? "images.unfavorite" : "images.favorite"),
            children: /* @__PURE__ */ f.jsx(Eg, { size: 15, strokeWidth: 1.5 })
          }
        ),
        /* @__PURE__ */ f.jsx(
          "button",
          {
            type: "button",
            className: "icon-button",
            onClick: () => void au(y),
            title: u("images.open"),
            "aria-label": u("images.open"),
            children: /* @__PURE__ */ f.jsx(Jn, { size: 15, strokeWidth: 1.5 })
          }
        ),
        /* @__PURE__ */ f.jsx(
          "button",
          {
            type: "button",
            className: "icon-button gallery-delete",
            onClick: () => Ye(y),
            title: u("images.delete"),
            "aria-label": u("images.delete"),
            children: /* @__PURE__ */ f.jsx(q1, { size: 15, strokeWidth: 1.5 })
          }
        )
      ] })
    ] }, y.id);
  }
  return /* @__PURE__ */ f.jsxs("div", { className: "gallery-view", ref: Ve, children: [
    /* @__PURE__ */ f.jsxs("div", { className: "gallery-column", children: [
      /* @__PURE__ */ f.jsxs("header", { className: "gallery-header", children: [
        /* @__PURE__ */ f.jsxs("div", { children: [
          /* @__PURE__ */ f.jsxs("h2", { className: "gallery-title", children: [
            /* @__PURE__ */ f.jsx("span", { className: "gallery-title-icon", "aria-hidden": "true", children: /* @__PURE__ */ f.jsx(Jn, { size: 19, strokeWidth: 1.6 }) }),
            u("images.title"),
            /* @__PURE__ */ f.jsx("span", { className: "gallery-count-badge", children: d.length })
          ] }),
          /* @__PURE__ */ f.jsx("p", { className: "gallery-subtitle", children: u("images.subtitle") })
        ] }),
        /* @__PURE__ */ f.jsxs("div", { className: "gallery-header-actions", children: [
          /* @__PURE__ */ f.jsxs("label", { className: "gallery-filter", children: [
            /* @__PURE__ */ f.jsx("span", { children: u("images.filterProvider") }),
            /* @__PURE__ */ f.jsx(
              "select",
              {
                value: T,
                onChange: (y) => R(y.target.value),
                "aria-label": u("images.filterProvider"),
                children: Us.map((y) => /* @__PURE__ */ f.jsx("option", { value: y, children: y === "all" ? u("images.filter.all") : se(y) }, y))
              }
            )
          ] }),
          /* @__PURE__ */ f.jsxs(
            "button",
            {
              type: "button",
              className: "cta-button cta-ghost gallery-refresh-button",
              onClick: () => void Ae(),
              disabled: N,
              children: [
                /* @__PURE__ */ f.jsx(
                  jr,
                  {
                    size: 14,
                    strokeWidth: 1.7,
                    className: N ? "is-spinning" : void 0
                  }
                ),
                u("images.refresh")
              ]
            }
          )
        ] })
      ] }),
      Fa && /* @__PURE__ */ f.jsxs("p", { className: "gallery-error", role: "alert", children: [
        /* @__PURE__ */ f.jsx(Mr, { size: 15, strokeWidth: 1.7 }),
        Fa
      ] }),
      U && /* @__PURE__ */ f.jsx("p", { className: "gallery-notice", role: "status", children: U }),
      /* @__PURE__ */ f.jsx("section", { className: "gallery-studio", "aria-label": u("images.studioLabel"), children: /* @__PURE__ */ f.jsxs("form", { className: "gallery-studio-form", onSubmit: (y) => void ti(y), children: [
        /* @__PURE__ */ f.jsxs("div", { className: "gallery-prompt-row", children: [
          /* @__PURE__ */ f.jsxs("div", { className: "gallery-prompt-field", children: [
            /* @__PURE__ */ f.jsx(_g, { size: 17, strokeWidth: 1.6, "aria-hidden": "true" }),
            /* @__PURE__ */ f.jsx(
              "input",
              {
                value: j,
                onChange: (y) => F(y.target.value),
                placeholder: u("images.prompt"),
                "aria-label": u("images.promptLabel"),
                disabled: A
              }
            )
          ] }),
          /* @__PURE__ */ f.jsxs(
            "button",
            {
              type: "submit",
              className: "gallery-generate-button",
              disabled: A || !j.trim(),
              children: [
                /* @__PURE__ */ f.jsx(_g, { size: 15, strokeWidth: 1.8 }),
                u("images.generate")
              ]
            }
          ),
          /* @__PURE__ */ f.jsxs(
            "button",
            {
              type: "button",
              className: "cta-button cta-ghost gallery-secondary-button",
              onClick: () => Ea(null),
              disabled: A,
              children: [
                /* @__PURE__ */ f.jsx(Ii, { size: 15, strokeWidth: 1.6 }),
                u("images.declineFor")
              ]
            }
          )
        ] }),
        /* @__PURE__ */ f.jsxs("div", { className: "gallery-studio-controls", children: [
          /* @__PURE__ */ f.jsxs("div", { className: "gallery-control gallery-control--format", children: [
            /* @__PURE__ */ f.jsx("span", { className: "gallery-control-label", children: u("images.preset") }),
            /* @__PURE__ */ f.jsx(op, { t: u, disabled: A })
          ] }),
          /* @__PURE__ */ f.jsxs("div", { className: "gallery-control gallery-control--provider", children: [
            /* @__PURE__ */ f.jsx("label", { className: "gallery-control-label", htmlFor: "gallery-image-provider", children: u("settings.images.provider") }),
            /* @__PURE__ */ f.jsx(
              "select",
              {
                id: "gallery-image-provider",
                className: "gallery-select",
                value: S.provider,
                onChange: (y) => dt(y.target.value),
                disabled: A || !G,
                children: Ds.map((y) => /* @__PURE__ */ f.jsx("option", { value: y.id, children: u(`images.provider.${y.id}`) }, y.id))
              }
            )
          ] }),
          /* @__PURE__ */ f.jsxs("div", { className: "gallery-control gallery-control--model", children: [
            /* @__PURE__ */ f.jsx("label", { className: "gallery-control-label", htmlFor: "gallery-image-model", children: u("settings.images.model") }),
            /* @__PURE__ */ f.jsxs("div", { className: "gallery-model-field", children: [
              /* @__PURE__ */ f.jsx(
                "select",
                {
                  id: "gallery-image-model",
                  className: "gallery-select",
                  value: S.model,
                  onChange: (y) => Pe(y.target.value),
                  disabled: A || !G || Pn.length === 0,
                  children: Pn.map((y) => /* @__PURE__ */ f.jsx("option", { value: y.id, children: y.label }, y.id))
                }
              ),
              /* @__PURE__ */ f.jsx(
                "button",
                {
                  type: "button",
                  className: "icon-button gallery-model-refresh",
                  onClick: () => void Ge(),
                  disabled: ut,
                  title: u("settings.images.modelsRefresh"),
                  "aria-label": u("settings.images.modelsRefresh"),
                  children: /* @__PURE__ */ f.jsx(
                    jr,
                    {
                      size: 14,
                      strokeWidth: 1.7,
                      className: ut ? "is-spinning" : void 0
                    }
                  )
                }
              )
            ] }),
            /* @__PURE__ */ f.jsx(
              "span",
              {
                className: `gallery-control-status ${bt ? "is-error" : ""}`,
                role: "status",
                children: !G || ut ? u("settings.images.modelsLoading") : bt ? u("settings.images.modelsError", { error: bt }) : nt.length > 0 ? u("settings.images.modelsFound", { count: nt.length }) : u("images.noModels")
              }
            )
          ] }),
          et.cloud && /* @__PURE__ */ f.jsxs("div", { className: "gallery-control gallery-control--cloud", children: [
            /* @__PURE__ */ f.jsx("label", { className: "gallery-control-label", htmlFor: "gallery-cloud-provider", children: u("images.cloudProvider") }),
            /* @__PURE__ */ f.jsxs(
              "select",
              {
                id: "gallery-cloud-provider",
                className: "gallery-select",
                value: S.providerId,
                onChange: (y) => Fn(y.target.value),
                disabled: A || !G,
                children: [
                  !Wa.some(
                    (y) => y.id === S.providerId
                  ) && /* @__PURE__ */ f.jsx("option", { value: "", children: "—" }),
                  Wa.map((y) => /* @__PURE__ */ f.jsx("option", { value: y.id, children: y.label }, y.id))
                ]
              }
            )
          ] })
        ] }),
        et.cloud && !S.cloudEnabled && /* @__PURE__ */ f.jsxs("p", { className: "gallery-cloud-warning", role: "status", children: [
          /* @__PURE__ */ f.jsx(Mr, { size: 14, strokeWidth: 1.7, "aria-hidden": "true" }),
          u("images.cloudDisabledWarning")
        ] }),
        /* @__PURE__ */ f.jsxs("div", { className: "gallery-studio-footer", children: [
          /* @__PURE__ */ f.jsxs("div", { className: "gallery-format-summary", children: [
            /* @__PURE__ */ f.jsxs(
              "div",
              {
                className: "gallery-preset-frame",
                style: { aspectRatio: `${ee.width} / ${ee.height}` },
                "aria-label": u("images.presetPreview", {
                  width: ee.width,
                  height: ee.height
                }),
                role: "img",
                children: [
                  /* @__PURE__ */ f.jsx("span", { children: pt.ratio }),
                  Ct && pt.safe_area && /* @__PURE__ */ f.jsx(
                    "span",
                    {
                      className: "gallery-safe-guide gallery-safe-guide--preview",
                      "aria-hidden": "true",
                      style: {
                        left: `${pt.safe_area.x / pt.width * 100}%`,
                        top: `${pt.safe_area.y / pt.height * 100}%`,
                        width: `${pt.safe_area.width / pt.width * 100}%`,
                        height: `${pt.safe_area.height / pt.height * 100}%`
                      }
                    }
                  )
                ]
              }
            ),
            /* @__PURE__ */ f.jsxs("div", { className: "gallery-format-text", children: [
              /* @__PURE__ */ f.jsxs("strong", { children: [
                u(`social.platform.${pt.platform}`),
                " ·",
                " ",
                u(pt.label_key)
              ] }),
              /* @__PURE__ */ f.jsxs("span", { children: [
                ee.width,
                "×",
                ee.height,
                " · ",
                pt.ratio,
                " ·",
                " ",
                u(pt.usage_key)
              ] })
            ] })
          ] }),
          /* @__PURE__ */ f.jsxs("div", { className: "gallery-studio-options", children: [
            et.cloud && /* @__PURE__ */ f.jsxs("label", { className: "gallery-inline-check", title: u("settings.images.cloudHint"), children: [
              /* @__PURE__ */ f.jsx(
                "input",
                {
                  type: "checkbox",
                  checked: S.cloudEnabled,
                  onChange: (y) => Zl(y.target.checked),
                  disabled: A
                }
              ),
              /* @__PURE__ */ f.jsx("span", { children: u("images.cloudAuthorized") })
            ] }),
            /* @__PURE__ */ f.jsxs("label", { className: "gallery-inline-control", title: u("images.anchor"), children: [
              /* @__PURE__ */ f.jsx("span", { children: u("images.anchor") }),
              /* @__PURE__ */ f.jsxs(
                "select",
                {
                  value: Z,
                  onChange: (y) => Mt(y.target.value),
                  disabled: A,
                  "aria-label": u("images.anchor"),
                  children: [
                    /* @__PURE__ */ f.jsx("option", { value: "center", children: u("images.anchor.center") }),
                    /* @__PURE__ */ f.jsx("option", { value: "top", children: u("images.anchor.top") }),
                    /* @__PURE__ */ f.jsx("option", { value: "bottom", children: u("images.anchor.bottom") })
                  ]
                }
              )
            ] }),
            /* @__PURE__ */ f.jsxs("label", { className: "gallery-inline-check", title: u("images.adaptNetworkHint"), children: [
              /* @__PURE__ */ f.jsx(
                "input",
                {
                  type: "checkbox",
                  checked: at,
                  onChange: (y) => ft(y.target.checked),
                  disabled: A
                }
              ),
              /* @__PURE__ */ f.jsx("span", { children: u("images.adaptNetwork") })
            ] }),
            /* @__PURE__ */ f.jsxs("label", { className: "gallery-inline-check", title: u("images.showGuides"), children: [
              /* @__PURE__ */ f.jsx(
                "input",
                {
                  type: "checkbox",
                  checked: Ct,
                  onChange: (y) => Q(y.target.checked),
                  disabled: A
                }
              ),
              /* @__PURE__ */ f.jsx("span", { children: u("images.showGuides") })
            ] }),
            /* @__PURE__ */ f.jsxs("label", { className: "gallery-inline-control", title: u("images.exportFormat"), children: [
              /* @__PURE__ */ f.jsx("span", { children: u("images.exportFormat") }),
              /* @__PURE__ */ f.jsxs(
                "select",
                {
                  value: ct,
                  onChange: (y) => $(y.target.value),
                  "aria-label": u("images.exportFormat"),
                  children: [
                    /* @__PURE__ */ f.jsx("option", { value: "png", children: u("images.exportFormat.png") }),
                    /* @__PURE__ */ f.jsx("option", { value: "jpeg", children: u("images.exportFormat.jpeg") })
                  ]
                }
              )
            ] }),
            ct === "jpeg" && /* @__PURE__ */ f.jsxs("label", { className: "gallery-inline-control", title: u("images.exportQuality"), children: [
              /* @__PURE__ */ f.jsx("span", { children: u("images.exportQuality") }),
              /* @__PURE__ */ f.jsx(
                "input",
                {
                  type: "number",
                  min: 10,
                  max: 100,
                  value: rt,
                  onChange: (y) => Y(Number(y.target.value)),
                  "aria-label": u("images.exportQuality"),
                  className: "gallery-quality-input"
                }
              )
            ] })
          ] })
        ] })
      ] }) }),
      P.length > 0 && /* @__PURE__ */ f.jsxs("section", { className: "gallery-jobs", "aria-label": u("images.jobsTitle"), children: [
        /* @__PURE__ */ f.jsx("h3", { className: "gallery-jobs-title", children: u("images.jobsTitle") }),
        P.slice(0, 4).map((y) => {
          const X = sp(y);
          return /* @__PURE__ */ f.jsxs("div", { className: "gallery-job", children: [
            /* @__PURE__ */ f.jsxs("div", { className: "gallery-job-head", children: [
              /* @__PURE__ */ f.jsx("strong", { title: y.job.prompt, children: iu(y.job.prompt || u("images.noPrompt")) }),
              /* @__PURE__ */ f.jsx("span", { className: `gallery-job-status is-${y.job.status}`, children: u(`images.jobStatus.${y.job.status}`) }),
              /* @__PURE__ */ f.jsx("span", { className: "gallery-job-progress", children: u("images.jobProgress", {
                completed: y.job.completed,
                total: y.job.total
              }) }),
              y.items.some((lt) => lt.status === "done") && /* @__PURE__ */ f.jsx(
                "button",
                {
                  type: "button",
                  className: "icon-button",
                  onClick: () => void ve(y.job.groupId, y.job.prompt),
                  title: u("images.exportZip"),
                  "aria-label": u("images.exportZip"),
                  children: /* @__PURE__ */ f.jsx(Er, { size: 14, strokeWidth: 1.6 })
                }
              ),
              X && /* @__PURE__ */ f.jsx(
                "button",
                {
                  type: "button",
                  className: "icon-button",
                  onClick: () => void ws(y.job.id),
                  title: u("images.jobCancel"),
                  "aria-label": u("images.jobCancel"),
                  children: /* @__PURE__ */ f.jsx(R1, { size: 14, strokeWidth: 1.6 })
                }
              )
            ] }),
            /* @__PURE__ */ f.jsx(
              "progress",
              {
                max: Math.max(1, y.job.total),
                value: y.job.completed,
                "aria-label": u("images.jobsTitle")
              }
            ),
            /* @__PURE__ */ f.jsx("ul", { className: "gallery-job-items", children: y.items.map((lt) => {
              const ll = $e(lt.presetId) ? u("images.jobItemLabel", {
                platform: $a(lt.platform),
                preset: Nl(lt.presetId) ?? lt.presetId,
                width: lt.width,
                height: lt.height
              }) : u("images.jobItemLabel", {
                platform: $a(lt.platform),
                preset: lt.presetId,
                width: lt.width,
                height: lt.height
              });
              return /* @__PURE__ */ f.jsxs("li", { className: `is-${lt.status}`, children: [
                /* @__PURE__ */ f.jsx("span", { children: ll }),
                /* @__PURE__ */ f.jsxs("span", { children: [
                  u(`images.jobStatus.${lt.status}`),
                  lt.error ? ` — ${lt.error}` : ""
                ] })
              ] }, lt.id);
            }) })
          ] }, y.job.id);
        })
      ] }),
      /* @__PURE__ */ f.jsx(
        "section",
        {
          ref: Pt,
          className: `gallery-grid ${jl ? "gallery-grid--virtual" : ""}`,
          style: jl ? { height: Il.getTotalSize() } : void 0,
          "aria-label": u("images.title"),
          children: N ? /* @__PURE__ */ f.jsx("p", { className: "gallery-empty", children: u("images.loading") }) : el.length === 0 ? /* @__PURE__ */ f.jsxs("div", { className: "gallery-empty-state", children: [
            /* @__PURE__ */ f.jsx(Jn, { size: 28, strokeWidth: 1.3 }),
            /* @__PURE__ */ f.jsx("p", { children: u("images.empty") }),
            /* @__PURE__ */ f.jsx("p", { className: "gallery-empty-hint", children: u("images.emptyHint") })
          ] }) : jl ? Il.getVirtualItems().map((y) => {
            const X = kl[y.index];
            return X ? /* @__PURE__ */ f.jsx(
              "div",
              {
                className: "gallery-row",
                "data-index": y.index,
                ref: Il.measureElement,
                style: {
                  gridTemplateColumns: `repeat(${xa}, minmax(0, 1fr))`,
                  transform: `translateY(${y.start - za}px)`
                },
                children: X.map((lt) => rl(lt))
              },
              y.key
            ) : null;
          }) : el.map((y) => rl(y))
        }
      )
    ] }),
    Tt && /* @__PURE__ */ f.jsx(
      "div",
      {
        className: "modal-backdrop",
        role: "dialog",
        "aria-modal": "true",
        "aria-label": u("images.detailTitle"),
        children: /* @__PURE__ */ f.jsxs("div", { className: "modal gallery-detail-modal", children: [
          /* @__PURE__ */ f.jsxs("header", { className: "modal-header", children: [
            /* @__PURE__ */ f.jsxs("div", { className: "modal-title", children: [
              /* @__PURE__ */ f.jsx("span", { className: "modal-icon", children: /* @__PURE__ */ f.jsx(Jn, { size: 18, strokeWidth: 1.5 }) }),
              /* @__PURE__ */ f.jsx("h2", { children: u("images.detailTitle") })
            ] }),
            /* @__PURE__ */ f.jsx(
              "button",
              {
                type: "button",
                className: "icon-button",
                onClick: () => Kl(null),
                "aria-label": u("common.close"),
                children: /* @__PURE__ */ f.jsx(Rr, { size: 16, strokeWidth: 1.6 })
              }
            )
          ] }),
          /* @__PURE__ */ f.jsxs("div", { className: "modal-body gallery-detail-body", children: [
            /* @__PURE__ */ f.jsxs("div", { className: "gallery-detail-image-wrap", children: [
              /* @__PURE__ */ f.jsx(
                "img",
                {
                  src: vg(Tt.path),
                  alt: Tt.prompt || u("images.noPrompt"),
                  className: "gallery-detail-image"
                }
              ),
              Ct && (() => {
                const y = Tt.presetId ? $e(Tt.presetId) : void 0, X = y == null ? void 0 : y.safe_area;
                return X ? /* @__PURE__ */ f.jsx(
                  "span",
                  {
                    className: "gallery-safe-guide gallery-safe-guide--detail",
                    "aria-hidden": "true",
                    style: {
                      left: `${X.x / Tt.width * 100}%`,
                      top: `${X.y / Tt.height * 100}%`,
                      width: `${X.width / Tt.width * 100}%`,
                      height: `${X.height / Tt.height * 100}%`
                    }
                  }
                ) : null;
              })()
            ] }),
            /* @__PURE__ */ f.jsxs("dl", { className: "gallery-detail-meta", children: [
              /* @__PURE__ */ f.jsxs("div", { children: [
                /* @__PURE__ */ f.jsx("dt", { children: u("images.filter") }),
                /* @__PURE__ */ f.jsx("dd", { children: se(Tt.provider) })
              ] }),
              Tt.model && /* @__PURE__ */ f.jsxs("div", { children: [
                /* @__PURE__ */ f.jsx("dt", { children: u("settings.images.model") }),
                /* @__PURE__ */ f.jsx("dd", { children: Tt.model })
              ] }),
              /* @__PURE__ */ f.jsxs("div", { children: [
                /* @__PURE__ */ f.jsx("dt", { children: u("images.size") }),
                /* @__PURE__ */ f.jsxs("dd", { children: [
                  Tt.width,
                  " × ",
                  Tt.height
                ] })
              ] }),
              Tt.platform && /* @__PURE__ */ f.jsxs("div", { children: [
                /* @__PURE__ */ f.jsx("dt", { children: u("images.detailPlatform") }),
                /* @__PURE__ */ f.jsx("dd", { children: $a(Tt.platform) })
              ] }),
              Tt.presetId && /* @__PURE__ */ f.jsxs("div", { children: [
                /* @__PURE__ */ f.jsx("dt", { children: u("images.detailPreset") }),
                /* @__PURE__ */ f.jsx("dd", { children: Nl(Tt.presetId) ?? Tt.presetId })
              ] }),
              /* @__PURE__ */ f.jsxs("div", { children: [
                /* @__PURE__ */ f.jsx("dt", { children: u("images.detailPrompt") }),
                /* @__PURE__ */ f.jsx("dd", { children: Tt.prompt || u("images.noPrompt") })
              ] }),
              Tt.promptUsed && Tt.promptUsed !== Tt.prompt && /* @__PURE__ */ f.jsxs("div", { children: [
                /* @__PURE__ */ f.jsx("dt", { children: u("images.detailPromptUsed") }),
                /* @__PURE__ */ f.jsx("dd", { children: Tt.promptUsed })
              ] })
            ] })
          ] }),
          /* @__PURE__ */ f.jsxs("footer", { className: "modal-body gallery-detail-actions", children: [
            /* @__PURE__ */ f.jsxs("label", { className: "gallery-inline-check", title: u("images.showGuides"), children: [
              /* @__PURE__ */ f.jsx(
                "input",
                {
                  type: "checkbox",
                  checked: Ct,
                  onChange: (y) => Q(y.target.checked),
                  "aria-label": u("images.showGuides")
                }
              ),
              /* @__PURE__ */ f.jsx("span", { children: u("images.showGuides") })
            ] }),
            Tt.presetId && ((Ta = $e(Tt.presetId)) == null ? void 0 : Ta.safe_area) && /* @__PURE__ */ f.jsxs(
              "button",
              {
                type: "button",
                className: "cta-button cta-ghost",
                title: u("images.exportGuidesHint"),
                onClick: () => void eu(Tt, !0),
                children: [
                  /* @__PURE__ */ f.jsx(Er, { size: 14, strokeWidth: 1.5 }),
                  u("images.exportWithGuides")
                ]
              }
            ),
            /* @__PURE__ */ f.jsxs(
              "button",
              {
                type: "button",
                className: "cta-button cta-primary",
                onClick: () => Ea(Tt),
                children: [
                  /* @__PURE__ */ f.jsx(Ii, { size: 14, strokeWidth: 1.5 }),
                  u("images.detailDecline")
                ]
              }
            ),
            /* @__PURE__ */ f.jsxs(
              "button",
              {
                type: "button",
                className: "cta-button cta-ghost",
                onClick: () => void nu(Tt),
                children: [
                  /* @__PURE__ */ f.jsx(Jn, { size: 14, strokeWidth: 1.5 }),
                  u("images.openExternal")
                ]
              }
            ),
            /* @__PURE__ */ f.jsxs(
              "button",
              {
                type: "button",
                className: "cta-button cta-ghost",
                onClick: () => void tu(Tt),
                children: [
                  /* @__PURE__ */ f.jsx(bg, { size: 14, strokeWidth: 1.5 }),
                  u("images.sendToChat")
                ]
              }
            )
          ] })
        ] })
      }
    ),
    /* @__PURE__ */ f.jsx(
      rp,
      {
        t: u,
        open: Jl,
        gallery: d,
        sourceImage: Ia,
        composerPrompt: j,
        onClose: () => ka(!1),
        onStarted: (y) => {
          mt(y), J(
            u("images.declineStarted", {
              count: y.items.length
            })
          ), I(), Ae();
        }
      }
    ),
    /* @__PURE__ */ f.jsx(
      hp,
      {
        open: tl !== null,
        title: u("images.deleteTitle"),
        message: u("images.deleteMessage", {
          prompt: (tl == null ? void 0 : tl.prompt) || u("images.noPrompt")
        }),
        confirmLabel: u("images.delete"),
        onCancel: () => Ye(null),
        onConfirm: () => {
          const y = tl;
          Ye(null), y && lu(y);
        }
      }
    )
  ] });
}
function vp({
  checked: o,
  onChange: h,
  label: s,
  hint: u
}) {
  return /* @__PURE__ */ f.jsxs("label", { className: "setting-toggle", children: [
    /* @__PURE__ */ f.jsxs("span", { children: [
      /* @__PURE__ */ f.jsx("strong", { children: s }),
      u && /* @__PURE__ */ f.jsx("span", { children: u })
    ] }),
    /* @__PURE__ */ f.jsx(
      "button",
      {
        type: "button",
        className: `switch ${o ? "is-on" : ""}`,
        role: "switch",
        "aria-checked": o,
        onClick: () => h(!o),
        children: /* @__PURE__ */ f.jsx("span", {})
      }
    )
  ] });
}
function yp() {
  const { setView: o, providers: h, t: s, update: u, get: d, imageProviderId: m } = Q1(), g = Tl(m), _ = d("images.baseUrl", g.baseUrl), T = d("images.providerId", ""), R = K.useMemo(
    () => In(m, h),
    [m, h]
  ), N = R.some(
    (j) => j.provider.id === T
  ) ? T : "", [p, A] = K.useState([]), [L, B] = K.useState(!1), [q, U] = K.useState(null), J = K.useCallback(async () => {
    if (zl()) {
      B(!0), U(null);
      try {
        const j = await Jt("images_models", {
          provider: m,
          baseUrl: _,
          providerId: T
        }), F = Array.isArray(j == null ? void 0 : j.models) ? [...j.models] : [];
        F.sort(
          (D, V) => (D.name || D.id).localeCompare(V.name || V.id, void 0, {
            sensitivity: "base"
          })
        ), A(F), U((j == null ? void 0 : j.error) ?? null);
      } catch (j) {
        A([]), U(Le(j));
      } finally {
        B(!1);
      }
    }
  }, [m, _, T]);
  return K.useEffect(() => {
    if (!zl() || !Xl(m) || T.trim()) return;
    const j = In(m, h), F = j.find((D) => D.provider.enabled && D.hasKey) ?? j[0];
    F && u("images.providerId", F.provider.id);
  }, [m, T, h, u]), K.useEffect(() => {
    if (!zl()) return;
    if (Xl(m) && !T.trim()) {
      A([]), U(null);
      return;
    }
    const j = window.setTimeout(() => {
      J();
    }, 350);
    return () => window.clearTimeout(j);
  }, [m, T, _, J]), /* @__PURE__ */ f.jsxs(f.Fragment, { children: [
    /* @__PURE__ */ f.jsx("h3", { children: s("settings.section.images") }),
    /* @__PURE__ */ f.jsx("p", { className: "settings-footnote", children: s("settings.images.intro") }),
    /* @__PURE__ */ f.jsxs("div", { className: "setting-row", children: [
      /* @__PURE__ */ f.jsxs("div", { children: [
        /* @__PURE__ */ f.jsx("strong", { children: s("settings.images.provider") }),
        /* @__PURE__ */ f.jsx("p", { children: s("settings.images.providerHint") })
      ] }),
      /* @__PURE__ */ f.jsx(
        "select",
        {
          value: m,
          onChange: (j) => {
            const F = Tl(j.target.value).id, D = Tl(F);
            if (u("images.provider", F), u("images.baseUrl", ""), u("images.model", D.model), u(
              "images.cloudEnabled",
              Xl(F) ? d("images.cloudEnabled", "false") : "false"
            ), Xl(F)) {
              const V = In(F, h), it = V.find((Z) => Z.provider.enabled && Z.hasKey) ?? V[0];
              u("images.providerId", (it == null ? void 0 : it.provider.id) ?? "");
            } else
              u("images.providerId", "");
          },
          children: Ds.map((j) => /* @__PURE__ */ f.jsx("option", { value: j.id, children: s(`images.provider.${j.id}`) }, j.id))
        }
      )
    ] }),
    Xl(m) && /* @__PURE__ */ f.jsxs(f.Fragment, { children: [
      /* @__PURE__ */ f.jsx(
        vp,
        {
          checked: d("images.cloudEnabled", "false") === "true",
          onChange: (j) => u("images.cloudEnabled", j ? "true" : "false"),
          label: s("settings.images.cloud"),
          hint: s("settings.images.cloudHint")
        }
      ),
      /* @__PURE__ */ f.jsxs("div", { className: "setting-row", children: [
        /* @__PURE__ */ f.jsxs("div", { children: [
          /* @__PURE__ */ f.jsx("strong", { children: s("settings.images.providerId") }),
          /* @__PURE__ */ f.jsx("p", { children: s("settings.images.providerIdHint") })
        ] }),
        /* @__PURE__ */ f.jsxs(
          "select",
          {
            value: N,
            onChange: (j) => u("images.providerId", j.target.value),
            children: [
              /* @__PURE__ */ f.jsx("option", { value: "", children: "—" }),
              R.map((j) => /* @__PURE__ */ f.jsxs("option", { value: j.provider.id, children: [
                j.provider.name,
                j.hasKey ? "" : " (clé absente)"
              ] }, j.provider.id))
            ]
          }
        )
      ] })
    ] }),
    /* @__PURE__ */ f.jsxs("div", { className: "setting-row", children: [
      /* @__PURE__ */ f.jsxs("div", { children: [
        /* @__PURE__ */ f.jsx("strong", { children: s("settings.images.baseUrl") }),
        /* @__PURE__ */ f.jsx("p", { children: s("settings.images.baseUrlHint") })
      ] }),
      /* @__PURE__ */ f.jsx(
        "input",
        {
          type: "text",
          value: d("images.baseUrl", Tl(m).baseUrl),
          placeholder: Tl(m).baseUrl,
          onChange: (j) => u("images.baseUrl", j.target.value)
        }
      )
    ] }),
    /* @__PURE__ */ f.jsxs("div", { className: "setting-row", children: [
      /* @__PURE__ */ f.jsxs("div", { children: [
        /* @__PURE__ */ f.jsx("strong", { children: s("settings.images.model") }),
        /* @__PURE__ */ f.jsx("p", { children: s("settings.images.modelHint") })
      ] }),
      /* @__PURE__ */ f.jsxs("div", { className: "settings-images-model-field", children: [
        /* @__PURE__ */ f.jsxs("div", { className: "settings-inline-fields", children: [
          p.length > 0 ? /* @__PURE__ */ f.jsxs(
            "select",
            {
              "aria-label": s("settings.images.model"),
              value: d("images.model", g.model),
              onChange: (j) => u("images.model", j.target.value),
              children: [
                !p.some(
                  (j) => j.id === d("images.model", g.model)
                ) && d("images.model", g.model) && /* @__PURE__ */ f.jsx("option", { value: d("images.model", g.model), children: d("images.model", g.model) }),
                p.map((j) => /* @__PURE__ */ f.jsx("option", { value: j.id, children: j.name && j.name !== j.id ? `${j.name} — ${j.id}` : j.id }, j.id))
              ]
            }
          ) : /* @__PURE__ */ f.jsx(
            "input",
            {
              type: "text",
              autoComplete: "off",
              "aria-label": s("settings.images.model"),
              value: d("images.model", g.model),
              placeholder: g.model,
              onChange: (j) => u("images.model", j.target.value)
            }
          ),
          /* @__PURE__ */ f.jsx(
            "button",
            {
              type: "button",
              className: "icon-button",
              onClick: () => void J(),
              disabled: L,
              title: s("settings.images.modelsRefresh"),
              "aria-label": s("settings.images.modelsRefresh"),
              children: /* @__PURE__ */ f.jsx(jr, { size: 14, strokeWidth: 1.6 })
            }
          )
        ] }),
        (L || q || p.length > 0) && /* @__PURE__ */ f.jsx(
          "p",
          {
            className: `settings-images-models-status ${q ? "is-error" : ""}`,
            role: "status",
            children: L ? s("settings.images.modelsLoading") : q ? s("settings.images.modelsError", { error: q }) : p.length > 0 ? s("settings.images.modelsFound", { count: p.length }) : null
          }
        )
      ] })
    ] }),
    /* @__PURE__ */ f.jsxs("div", { className: "setting-row", children: [
      /* @__PURE__ */ f.jsxs("div", { children: [
        /* @__PURE__ */ f.jsx("strong", { children: s("settings.images.size") }),
        /* @__PURE__ */ f.jsx("p", { children: s("settings.images.sizeHint") })
      ] }),
      /* @__PURE__ */ f.jsxs("div", { className: "settings-inline-fields", children: [
        /* @__PURE__ */ f.jsx(
          "select",
          {
            value: String(Mg(Number(d("images.width", "1024")))),
            onChange: (j) => u("images.width", j.target.value),
            children: jg.map((j) => /* @__PURE__ */ f.jsx("option", { value: String(j), children: j }, j))
          }
        ),
        /* @__PURE__ */ f.jsx("span", { children: "×" }),
        /* @__PURE__ */ f.jsx(
          "select",
          {
            value: String(Mg(Number(d("images.height", "1024")))),
            onChange: (j) => u("images.height", j.target.value),
            children: jg.map((j) => /* @__PURE__ */ f.jsx("option", { value: String(j), children: j }, j))
          }
        )
      ] })
    ] }),
    !Xl(m) && /* @__PURE__ */ f.jsxs(f.Fragment, { children: [
      /* @__PURE__ */ f.jsxs("div", { className: "setting-row", children: [
        /* @__PURE__ */ f.jsxs("div", { children: [
          /* @__PURE__ */ f.jsx("strong", { children: s("settings.images.steps") }),
          /* @__PURE__ */ f.jsx("p", { children: s("settings.images.stepsHint") })
        ] }),
        /* @__PURE__ */ f.jsx(
          "input",
          {
            type: "number",
            min: 1,
            max: 80,
            value: d("images.steps", "25"),
            onChange: (j) => u("images.steps", j.target.value)
          }
        )
      ] }),
      /* @__PURE__ */ f.jsxs("div", { className: "setting-row", children: [
        /* @__PURE__ */ f.jsxs("div", { children: [
          /* @__PURE__ */ f.jsx("strong", { children: s("settings.images.negative") }),
          /* @__PURE__ */ f.jsx("p", { children: s("settings.images.negativeHint") })
        ] }),
        /* @__PURE__ */ f.jsx(
          "input",
          {
            type: "text",
            value: d("images.negativePrompt", ""),
            onChange: (j) => u("images.negativePrompt", j.target.value)
          }
        )
      ] })
    ] }),
    /* @__PURE__ */ f.jsxs("div", { className: "setting-row", children: [
      /* @__PURE__ */ f.jsxs("div", { children: [
        /* @__PURE__ */ f.jsx("strong", { children: s("settings.images.timeout") }),
        /* @__PURE__ */ f.jsx("p", { children: s("settings.images.timeoutHint") })
      ] }),
      /* @__PURE__ */ f.jsx(
        "input",
        {
          type: "number",
          min: 5,
          max: 600,
          value: d("images.timeoutSec", "180"),
          onChange: (j) => u("images.timeoutSec", j.target.value)
        }
      )
    ] }),
    /* @__PURE__ */ f.jsxs("div", { className: "setting-row", children: [
      /* @__PURE__ */ f.jsxs("div", { children: [
        /* @__PURE__ */ f.jsx("strong", { children: s("images.title") }),
        /* @__PURE__ */ f.jsx("p", { children: s("images.emptyHint") })
      ] }),
      /* @__PURE__ */ f.jsx("button", { type: "button", className: "cta-button", onClick: () => o("images"), children: s("settings.images.openGallery") })
    ] }),
    /* @__PURE__ */ f.jsx("h4", { className: "settings-subtitle", children: s("settings.images.visionTitle") }),
    /* @__PURE__ */ f.jsx("p", { className: "settings-footnote", children: s("settings.images.visionProviderHint") }),
    /* @__PURE__ */ f.jsxs("div", { className: "setting-row", children: [
      /* @__PURE__ */ f.jsxs("div", { children: [
        /* @__PURE__ */ f.jsx("strong", { children: s("settings.images.visionProvider") }),
        /* @__PURE__ */ f.jsx("p", { children: s("settings.images.visionProviderHint") })
      ] }),
      /* @__PURE__ */ f.jsxs(
        "select",
        {
          value: d("vision.provider", ""),
          onChange: (j) => u("vision.provider", j.target.value),
          children: [
            /* @__PURE__ */ f.jsx("option", { value: "", children: "—" }),
            h.map((j) => /* @__PURE__ */ f.jsx("option", { value: j.provider.id, children: j.provider.name }, j.provider.id))
          ]
        }
      )
    ] }),
    /* @__PURE__ */ f.jsxs("div", { className: "setting-row", children: [
      /* @__PURE__ */ f.jsxs("div", { children: [
        /* @__PURE__ */ f.jsx("strong", { children: s("settings.images.visionModel") }),
        /* @__PURE__ */ f.jsx("p", { children: s("settings.images.visionModelHint") })
      ] }),
      /* @__PURE__ */ f.jsx(
        "input",
        {
          type: "text",
          value: d("vision.model", ""),
          placeholder: "qwen2.5-vl:7b",
          onChange: (j) => u("vision.model", j.target.value)
        }
      )
    ] })
  ] });
}
function pp(o, h) {
  Tg(h);
  const s = Jy.createRoot(o), u = (d) => {
    s.render(d.slot === "settings" ? /* @__PURE__ */ f.jsx(yp, {}) : /* @__PURE__ */ f.jsx(gp, {}));
  };
  return u(h), {
    update(d) {
      Tg(d), u(d);
    },
    unmount() {
      s.unmount();
    }
  };
}
export {
  pp as mount
};
