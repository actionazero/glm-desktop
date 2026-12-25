function wy(o) {
  return o && o.__esModule && Object.prototype.hasOwnProperty.call(o, "default") ? o.default : o;
}
var fr = { exports: {} }, Xi = {};
/**
 * @license React
 * react-jsx-runtime.production.js
 *
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This source code is licensed under the MIT license found in the
 * LICENSE file in the root directory of this source tree.
 */
var tg;
function qy() {
  if (tg) return Xi;
  tg = 1;
  var o = Symbol.for("react.transitional.element"), h = Symbol.for("react.fragment");
  function c(u, d, m) {
    var v = null;
    if (m !== void 0 && (v = "" + m), d.key !== void 0 && (v = "" + d.key), "key" in d) {
      m = {};
      for (var _ in d)
        _ !== "key" && (m[_] = d[_]);
    } else m = d;
    return d = m.ref, {
      $$typeof: o,
      type: u,
      key: v,
      ref: d !== void 0 ? d : null,
      props: m
    };
  }
  return Xi.Fragment = h, Xi.jsx = c, Xi.jsxs = c, Xi;
}
var eg;
function By() {
  return eg || (eg = 1, fr.exports = qy()), fr.exports;
}
var f = By(), dr = { exports: {} }, Zi = {}, hr = { exports: {} }, mr = {};
/**
 * @license React
 * scheduler.production.js
 *
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This source code is licensed under the MIT license found in the
 * LICENSE file in the root directory of this source tree.
 */
var lg;
function Ly() {
  return lg || (lg = 1, (function(o) {
    function h(L, I) {
      var lt = L.length;
      L.push(I);
      t: for (; 0 < lt; ) {
        var gt = lt - 1 >>> 1, dt = L[gt];
        if (0 < d(dt, I))
          L[gt] = I, L[lt] = dt, lt = gt;
        else break t;
      }
    }
    function c(L) {
      return L.length === 0 ? null : L[0];
    }
    function u(L) {
      if (L.length === 0) return null;
      var I = L[0], lt = L.pop();
      if (lt !== I) {
        L[0] = lt;
        t: for (var gt = 0, dt = L.length, ue = dt >>> 1; gt < ue; ) {
          var _e = 2 * (gt + 1) - 1, zl = L[_e], S = _e + 1, G = L[S];
          if (0 > d(zl, lt))
            S < dt && 0 > d(G, zl) ? (L[gt] = G, L[S] = lt, gt = S) : (L[gt] = zl, L[_e] = lt, gt = _e);
          else if (S < dt && 0 > d(G, lt))
            L[gt] = G, L[S] = lt, gt = S;
          else break t;
        }
      }
      return I;
    }
    function d(L, I) {
      var lt = L.sortIndex - I.sortIndex;
      return lt !== 0 ? lt : L.id - I.id;
    }
    if (o.unstable_now = void 0, typeof performance == "object" && typeof performance.now == "function") {
      var m = performance;
      o.unstable_now = function() {
        return m.now();
      };
    } else {
      var v = Date, _ = v.now();
      o.unstable_now = function() {
        return v.now() - _;
      };
    }
    var O = [], C = [], z = 1, p = null, D = 3, Y = !1, q = !1, B = !1, R = !1, J = typeof setTimeout == "function" ? setTimeout : null, M = typeof clearTimeout == "function" ? clearTimeout : null, Q = typeof setImmediate < "u" ? setImmediate : null;
    function U(L) {
      for (var I = c(C); I !== null; ) {
        if (I.callback === null) u(C);
        else if (I.startTime <= L)
          u(C), I.sortIndex = I.expirationTime, h(O, I);
        else break;
        I = c(C);
      }
    }
    function k(L) {
      if (B = !1, U(L), !q)
        if (c(O) !== null)
          q = !0, st || (st = !0, Nt());
        else {
          var I = c(C);
          I !== null && et(k, I.startTime - L);
        }
    }
    var st = !1, F = -1, it = 5, Yt = -1;
    function wt() {
      return R ? !0 : !(o.unstable_now() - Yt < it);
    }
    function Ut() {
      if (R = !1, st) {
        var L = o.unstable_now();
        Yt = L;
        var I = !0;
        try {
          t: {
            q = !1, B && (B = !1, M(F), F = -1), Y = !0;
            var lt = D;
            try {
              e: {
                for (U(L), p = c(O); p !== null && !(p.expirationTime > L && wt()); ) {
                  var gt = p.callback;
                  if (typeof gt == "function") {
                    p.callback = null, D = p.priorityLevel;
                    var dt = gt(
                      p.expirationTime <= L
                    );
                    if (L = o.unstable_now(), typeof dt == "function") {
                      p.callback = dt, U(L), I = !0;
                      break e;
                    }
                    p === c(O) && u(O), U(L);
                  } else u(O);
                  p = c(O);
                }
                if (p !== null) I = !0;
                else {
                  var ue = c(C);
                  ue !== null && et(
                    k,
                    ue.startTime - L
                  ), I = !1;
                }
              }
              break t;
            } finally {
              p = null, D = lt, Y = !1;
            }
            I = void 0;
          }
        } finally {
          I ? Nt() : st = !1;
        }
      }
    }
    var Nt;
    if (typeof Q == "function")
      Nt = function() {
        Q(Ut);
      };
    else if (typeof MessageChannel < "u") {
      var ft = new MessageChannel(), Z = ft.port2;
      ft.port1.onmessage = Ut, Nt = function() {
        Z.postMessage(null);
      };
    } else
      Nt = function() {
        J(Ut, 0);
      };
    function et(L, I) {
      F = J(function() {
        L(o.unstable_now());
      }, I);
    }
    o.unstable_IdlePriority = 5, o.unstable_ImmediatePriority = 1, o.unstable_LowPriority = 4, o.unstable_NormalPriority = 3, o.unstable_Profiling = null, o.unstable_UserBlockingPriority = 2, o.unstable_cancelCallback = function(L) {
      L.callback = null;
    }, o.unstable_forceFrameRate = function(L) {
      0 > L || 125 < L ? console.error(
        "forceFrameRate takes a positive int between 0 and 125, forcing frame rates higher than 125 fps is not supported"
      ) : it = 0 < L ? Math.floor(1e3 / L) : 5;
    }, o.unstable_getCurrentPriorityLevel = function() {
      return D;
    }, o.unstable_next = function(L) {
      switch (D) {
        case 1:
        case 2:
        case 3:
          var I = 3;
          break;
        default:
          I = D;
      }
      var lt = D;
      D = I;
      try {
        return L();
      } finally {
        D = lt;
      }
    }, o.unstable_requestPaint = function() {
      R = !0;
    }, o.unstable_runWithPriority = function(L, I) {
      switch (L) {
        case 1:
        case 2:
        case 3:
        case 4:
        case 5:
          break;
        default:
          L = 3;
      }
      var lt = D;
      D = L;
      try {
        return I();
      } finally {
        D = lt;
      }
    }, o.unstable_scheduleCallback = function(L, I, lt) {
      var gt = o.unstable_now();
      switch (typeof lt == "object" && lt !== null ? (lt = lt.delay, lt = typeof lt == "number" && 0 < lt ? gt + lt : gt) : lt = gt, L) {
        case 1:
          var dt = -1;
          break;
        case 2:
          dt = 250;
          break;
        case 5:
          dt = 1073741823;
          break;
        case 4:
          dt = 1e4;
          break;
        default:
          dt = 5e3;
      }
      return dt = lt + dt, L = {
        id: z++,
        callback: I,
        priorityLevel: L,
        startTime: lt,
        expirationTime: dt,
        sortIndex: -1
      }, lt > gt ? (L.sortIndex = lt, h(C, L), c(O) === null && L === c(C) && (B ? (M(F), F = -1) : B = !0, et(k, lt - gt))) : (L.sortIndex = dt, h(O, L), q || Y || (q = !0, st || (st = !0, Nt()))), L;
    }, o.unstable_shouldYield = wt, o.unstable_wrapCallback = function(L) {
      var I = D;
      return function() {
        var lt = D;
        D = I;
        try {
          return L.apply(this, arguments);
        } finally {
          D = lt;
        }
      };
    };
  })(mr)), mr;
}
var ag;
function Gy() {
  return ag || (ag = 1, hr.exports = Ly()), hr.exports;
}
var gr = { exports: {} }, rt = {};
/**
 * @license React
 * react.production.js
 *
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This source code is licensed under the MIT license found in the
 * LICENSE file in the root directory of this source tree.
 */
var ng;
function Yy() {
  if (ng) return rt;
  ng = 1;
  var o = Symbol.for("react.transitional.element"), h = Symbol.for("react.portal"), c = Symbol.for("react.fragment"), u = Symbol.for("react.strict_mode"), d = Symbol.for("react.profiler"), m = Symbol.for("react.consumer"), v = Symbol.for("react.context"), _ = Symbol.for("react.forward_ref"), O = Symbol.for("react.suspense"), C = Symbol.for("react.memo"), z = Symbol.for("react.lazy"), p = Symbol.for("react.activity"), D = Symbol.for("react.view_transition"), Y = Symbol.iterator;
  function q(S) {
    return S === null || typeof S != "object" ? null : (S = Y && S[Y] || S["@@iterator"], typeof S == "function" ? S : null);
  }
  var B = {
    isMounted: function() {
      return !1;
    },
    enqueueForceUpdate: function() {
    },
    enqueueReplaceState: function() {
    },
    enqueueSetState: function() {
    }
  }, R = Object.assign, J = {};
  function M(S, G, at) {
    this.props = S, this.context = G, this.refs = J, this.updater = at || B;
  }
  M.prototype.isReactComponent = {}, M.prototype.setState = function(S, G) {
    if (typeof S != "object" && typeof S != "function" && S != null)
      throw Error(
        "takes an object of state variables to update or a function which returns an object of state variables."
      );
    this.updater.enqueueSetState(this, S, G, "setState");
  }, M.prototype.forceUpdate = function(S) {
    this.updater.enqueueForceUpdate(this, S, "forceUpdate");
  };
  function Q() {
  }
  Q.prototype = M.prototype;
  function U(S, G, at) {
    this.props = S, this.context = G, this.refs = J, this.updater = at || B;
  }
  var k = U.prototype = new Q();
  k.constructor = U, R(k, M.prototype), k.isPureReactComponent = !0;
  var st = Array.isArray;
  function F() {
  }
  var it = { H: null, A: null, T: null, S: null }, Yt = Object.prototype.hasOwnProperty;
  function wt(S, G, at) {
    var nt = at.ref;
    return {
      $$typeof: o,
      type: S,
      key: G,
      ref: nt !== void 0 ? nt : null,
      props: at
    };
  }
  function Ut(S, G) {
    return wt(S.type, G, S.props);
  }
  function Nt(S) {
    return typeof S == "object" && S !== null && S.$$typeof === o;
  }
  function ft(S) {
    var G = { "=": "=0", ":": "=2" };
    return "$" + S.replace(/[=:]/g, function(at) {
      return G[at];
    });
  }
  var Z = /\/+/g;
  function et(S, G) {
    return typeof S == "object" && S !== null && S.key != null ? ft("" + S.key) : G.toString(36);
  }
  function L(S) {
    switch (S.status) {
      case "fulfilled":
        return S.value;
      case "rejected":
        throw S.reason;
      default:
        switch (typeof S.status == "string" ? S.then(F, F) : (S.status = "pending", S.then(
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
  function I(S, G, at, nt, pt) {
    var Tt = typeof S;
    (Tt === "undefined" || Tt === "boolean") && (S = null);
    var zt = !1;
    if (S === null) zt = !0;
    else
      switch (Tt) {
        case "bigint":
        case "string":
        case "number":
          zt = !0;
          break;
        case "object":
          switch (S.$$typeof) {
            case o:
            case h:
              zt = !0;
              break;
            case z:
              return zt = S._init, I(
                zt(S._payload),
                G,
                at,
                nt,
                pt
              );
          }
      }
    if (zt)
      return pt = pt(S), zt = nt === "" ? "." + et(S, 0) : nt, st(pt) ? (at = "", zt != null && (at = zt.replace(Z, "$&/") + "/"), I(pt, G, at, "", function(Pe) {
        return Pe;
      })) : pt != null && (Nt(pt) && (pt = Ut(
        pt,
        at + (pt.key == null || S && S.key === pt.key ? "" : ("" + pt.key).replace(
          Z,
          "$&/"
        ) + "/") + zt
      )), G.push(pt)), 1;
    zt = 0;
    var P = nt === "" ? "." : nt + ":";
    if (st(S))
      for (var ot = 0; ot < S.length; ot++)
        nt = S[ot], Tt = P + et(nt, ot), zt += I(
          nt,
          G,
          at,
          Tt,
          pt
        );
    else if (ot = q(S), typeof ot == "function")
      for (S = ot.call(S), ot = 0; !(nt = S.next()).done; )
        nt = nt.value, Tt = P + et(nt, ot++), zt += I(
          nt,
          G,
          at,
          Tt,
          pt
        );
    else if (Tt === "object") {
      if (typeof S.then == "function")
        return I(
          L(S),
          G,
          at,
          nt,
          pt
        );
      throw G = String(S), Error(
        "Objects are not valid as a React child (found: " + (G === "[object Object]" ? "object with keys {" + Object.keys(S).join(", ") + "}" : G) + "). If you meant to render a collection of children, use an array instead."
      );
    }
    return zt;
  }
  function lt(S, G, at) {
    if (S == null) return S;
    var nt = [], pt = 0;
    return I(S, nt, "", "", function(Tt) {
      return G.call(at, Tt, pt++);
    }), nt;
  }
  function gt(S) {
    if (S._status === -1) {
      var G = S._result, at = G();
      at.then(
        function(nt) {
          (S._status === 0 || S._status === -1) && (S._status = 1, S._result = nt, at.status === void 0 && (at.status = "fulfilled", at.value = nt));
        },
        function(nt) {
          (S._status === 0 || S._status === -1) && (S._status = 2, S._result = nt, at.status === void 0 && (at.status = "rejected", at.reason = nt));
        }
      ), S._status === -1 && (S._status = 0, S._result = at);
    }
    if (S._status === 1) return S._result.default;
    throw S._result;
  }
  var dt = typeof reportError == "function" ? reportError : function(S) {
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
    var G = it.T, at = {};
    at.types = G !== null ? G.types : null, it.T = at;
    try {
      var nt = S(), pt = it.S;
      pt !== null && pt(at, nt), typeof nt == "object" && nt !== null && typeof nt.then == "function" && nt.then(F, dt);
    } catch (Tt) {
      dt(Tt);
    } finally {
      G !== null && at.types !== null && (G.types = at.types), it.T = G;
    }
  }
  function _e(S) {
    var G = it.T;
    if (G !== null) {
      var at = G.types;
      at === null ? G.types = [S] : at.indexOf(S) === -1 && at.push(S);
    } else ue(_e.bind(null, S));
  }
  var zl = {
    map: lt,
    forEach: function(S, G, at) {
      lt(
        S,
        function() {
          G.apply(this, arguments);
        },
        at
      );
    },
    count: function(S) {
      var G = 0;
      return lt(S, function() {
        G++;
      }), G;
    },
    toArray: function(S) {
      return lt(S, function(G) {
        return G;
      }) || [];
    },
    only: function(S) {
      if (!Nt(S))
        throw Error(
          "React.Children.only expected to receive a single React element child."
        );
      return S;
    }
  };
  return rt.Activity = p, rt.Children = zl, rt.Component = M, rt.Fragment = c, rt.Profiler = d, rt.PureComponent = U, rt.StrictMode = u, rt.Suspense = O, rt.ViewTransition = D, rt.__CLIENT_INTERNALS_DO_NOT_USE_OR_WARN_USERS_THEY_CANNOT_UPGRADE = it, rt.__COMPILER_RUNTIME = {
    __proto__: null,
    c: function(S) {
      return it.H.useMemoCache(S);
    }
  }, rt.addTransitionType = _e, rt.cache = function(S) {
    return function() {
      return S.apply(null, arguments);
    };
  }, rt.cacheSignal = function() {
    return null;
  }, rt.cloneElement = function(S, G, at) {
    if (S == null)
      throw Error(
        "The argument must be a React element, but you passed " + S + "."
      );
    var nt = R({}, S.props), pt = S.key;
    if (G != null)
      for (Tt in G.key !== void 0 && (pt = "" + G.key), G)
        !Yt.call(G, Tt) || Tt === "key" || Tt === "__self" || Tt === "__source" || Tt === "ref" && G.ref === void 0 || (nt[Tt] = G[Tt]);
    var Tt = arguments.length - 2;
    if (Tt === 1) nt.children = at;
    else if (1 < Tt) {
      for (var zt = Array(Tt), P = 0; P < Tt; P++)
        zt[P] = arguments[P + 2];
      nt.children = zt;
    }
    return wt(S.type, pt, nt);
  }, rt.createContext = function(S) {
    return S = {
      $$typeof: v,
      _currentValue: S,
      _currentValue2: S,
      _threadCount: 0,
      Provider: null,
      Consumer: null
    }, S.Provider = S, S.Consumer = {
      $$typeof: m,
      _context: S
    }, S;
  }, rt.createElement = function(S, G, at) {
    var nt, pt = {}, Tt = null;
    if (G != null)
      for (nt in G.key !== void 0 && (Tt = "" + G.key), G)
        Yt.call(G, nt) && nt !== "key" && nt !== "__self" && nt !== "__source" && (pt[nt] = G[nt]);
    var zt = arguments.length - 2;
    if (zt === 1) pt.children = at;
    else if (1 < zt) {
      for (var P = Array(zt), ot = 0; ot < zt; ot++)
        P[ot] = arguments[ot + 2];
      pt.children = P;
    }
    if (S && S.defaultProps)
      for (nt in zt = S.defaultProps, zt)
        pt[nt] === void 0 && (pt[nt] = zt[nt]);
    return wt(S, Tt, pt);
  }, rt.createRef = function() {
    return { current: null };
  }, rt.forwardRef = function(S) {
    return { $$typeof: _, render: S };
  }, rt.isValidElement = Nt, rt.lazy = function(S) {
    return {
      $$typeof: z,
      _payload: { _status: -1, _result: S },
      _init: gt
    };
  }, rt.memo = function(S, G) {
    return {
      $$typeof: C,
      type: S,
      compare: G === void 0 ? null : G
    };
  }, rt.startTransition = ue, rt.unstable_useCacheRefresh = function() {
    return it.H.useCacheRefresh();
  }, rt.use = function(S) {
    return it.H.use(S);
  }, rt.useActionState = function(S, G, at) {
    return it.H.useActionState(S, G, at);
  }, rt.useCallback = function(S, G) {
    return it.H.useCallback(S, G);
  }, rt.useContext = function(S) {
    return it.H.useContext(S);
  }, rt.useDebugValue = function() {
  }, rt.useDeferredValue = function(S, G) {
    return it.H.useDeferredValue(S, G);
  }, rt.useEffect = function(S, G) {
    return it.H.useEffect(S, G);
  }, rt.useEffectEvent = function(S) {
    return it.H.useEffectEvent(S);
  }, rt.useId = function() {
    return it.H.useId();
  }, rt.useImperativeHandle = function(S, G, at) {
    return it.H.useImperativeHandle(S, G, at);
  }, rt.useInsertionEffect = function(S, G) {
    return it.H.useInsertionEffect(S, G);
  }, rt.useLayoutEffect = function(S, G) {
    return it.H.useLayoutEffect(S, G);
  }, rt.useMemo = function(S, G) {
    return it.H.useMemo(S, G);
  }, rt.useOptimistic = function(S, G) {
    return it.H.useOptimistic(S, G);
  }, rt.useReducer = function(S, G, at) {
    return it.H.useReducer(S, G, at);
  }, rt.useRef = function(S) {
    return it.H.useRef(S);
  }, rt.useState = function(S) {
    return it.H.useState(S);
  }, rt.useSyncExternalStore = function(S, G, at) {
    return it.H.useSyncExternalStore(
      S,
      G,
      at
    );
  }, rt.useTransition = function() {
    return it.H.useTransition();
  }, rt.version = "19.3.1", rt;
}
var ig;
function Mr() {
  return ig || (ig = 1, gr.exports = Yy()), gr.exports;
}
var vr = { exports: {} }, me = {};
/**
 * @license React
 * react-dom.production.js
 *
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This source code is licensed under the MIT license found in the
 * LICENSE file in the root directory of this source tree.
 */
var ug;
function Vy() {
  if (ug) return me;
  ug = 1;
  var o = Mr();
  function h(z) {
    var p = "https://react.dev/errors/" + z;
    if (1 < arguments.length) {
      p += "?args[]=" + encodeURIComponent(arguments[1]);
      for (var D = 2; D < arguments.length; D++)
        p += "&args[]=" + encodeURIComponent(arguments[D]);
    }
    return "Minified React error #" + z + "; visit " + p + " for the full message or use the non-minified dev environment for full errors and additional helpful warnings.";
  }
  function c() {
  }
  var u = {
    d: {
      f: c,
      r: function() {
        throw Error(h(522));
      },
      D: c,
      C: c,
      L: c,
      m: c,
      X: c,
      S: c,
      M: c
    },
    p: 0,
    findDOMNode: null
  }, d = Symbol.for("react.portal"), m = Symbol.for("react.recoverable"), v = Symbol.for("react.optimistic_key");
  function _(z, p, D) {
    var Y = 3 < arguments.length && arguments[3] !== void 0 ? arguments[3] : null;
    return {
      $$typeof: d,
      key: Y == null ? null : Y === v ? v : "" + Y,
      children: z,
      containerInfo: p,
      implementation: D
    };
  }
  var O = o.__CLIENT_INTERNALS_DO_NOT_USE_OR_WARN_USERS_THEY_CANNOT_UPGRADE;
  function C(z, p) {
    if (z === "font") return "";
    if (typeof p == "string")
      return p === "use-credentials" ? p : "";
  }
  return me.__DOM_INTERNALS_DO_NOT_USE_OR_WARN_USERS_THEY_CANNOT_UPGRADE = u, me.browser = function(z) {
    return { $$typeof: m, _reason: z };
  }, me.createPortal = function(z, p) {
    var D = 2 < arguments.length && arguments[2] !== void 0 ? arguments[2] : null;
    if (!p || p.nodeType !== 1 && p.nodeType !== 9 && p.nodeType !== 11)
      throw Error(h(299));
    return _(z, p, null, D);
  }, me.flushSync = function(z) {
    var p = O.T, D = u.p;
    try {
      if (O.T = null, u.p = 2, z) return z();
    } finally {
      O.T = p, u.p = D, u.d.f();
    }
  }, me.preconnect = function(z, p) {
    typeof z == "string" && (p ? (p = p.crossOrigin, p = typeof p == "string" ? p === "use-credentials" ? p : "" : void 0) : p = null, u.d.C(z, p));
  }, me.prefetchDNS = function(z) {
    typeof z == "string" && u.d.D(z);
  }, me.preinit = function(z, p) {
    if (typeof z == "string" && p && typeof p.as == "string") {
      var D = p.as, Y = C(D, p.crossOrigin), q = typeof p.integrity == "string" ? p.integrity : void 0, B = typeof p.fetchPriority == "string" ? p.fetchPriority : void 0;
      D === "style" ? u.d.S(
        z,
        typeof p.precedence == "string" ? p.precedence : void 0,
        {
          crossOrigin: Y,
          integrity: q,
          fetchPriority: B
        }
      ) : D === "script" && u.d.X(z, {
        crossOrigin: Y,
        integrity: q,
        fetchPriority: B,
        nonce: typeof p.nonce == "string" ? p.nonce : void 0
      });
    }
  }, me.preinitModule = function(z, p) {
    if (typeof z == "string")
      if (typeof p == "object" && p !== null) {
        if (p.as == null || p.as === "script") {
          var D = C(
            p.as,
            p.crossOrigin
          );
          u.d.M(z, {
            crossOrigin: D,
            integrity: typeof p.integrity == "string" ? p.integrity : void 0,
            nonce: typeof p.nonce == "string" ? p.nonce : void 0,
            fetchPriority: typeof p.fetchPriority == "string" ? p.fetchPriority : void 0
          });
        }
      } else p == null && u.d.M(z);
  }, me.preload = function(z, p) {
    if (typeof z == "string" && typeof p == "object" && p !== null && typeof p.as == "string") {
      var D = p.as, Y = C(D, p.crossOrigin);
      u.d.L(z, D, {
        crossOrigin: Y,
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
  }, me.preloadModule = function(z, p) {
    if (typeof z == "string")
      if (p) {
        var D = C(p.as, p.crossOrigin);
        u.d.m(z, {
          as: typeof p.as == "string" && p.as !== "script" ? p.as : void 0,
          crossOrigin: D,
          integrity: typeof p.integrity == "string" ? p.integrity : void 0,
          nonce: typeof p.nonce == "string" ? p.nonce : void 0,
          fetchPriority: typeof p.fetchPriority == "string" ? p.fetchPriority : void 0
        });
      } else u.d.m(z);
  }, me.requestFormReset = function(z) {
    u.d.r(z);
  }, me.unstable_batchedUpdates = function(z, p) {
    return z(p);
  }, me.useFormState = function(z, p, D) {
    return O.H.useFormState(z, p, D);
  }, me.useFormStatus = function() {
    return O.H.useHostTransitionStatus();
  }, me.version = "19.3.1", me;
}
var sg;
function Ag() {
  if (sg) return vr.exports;
  sg = 1;
  function o() {
    if (!(typeof __REACT_DEVTOOLS_GLOBAL_HOOK__ > "u" || typeof __REACT_DEVTOOLS_GLOBAL_HOOK__.checkDCE != "function"))
      try {
        __REACT_DEVTOOLS_GLOBAL_HOOK__.checkDCE(o);
      } catch (h) {
        console.error(h);
      }
  }
  return o(), vr.exports = Vy(), vr.exports;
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
var cg;
function Qy() {
  if (cg) return Zi;
  cg = 1;
  var o = Gy(), h = Mr(), c = Ag();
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
  function v(t) {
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
  function O(t) {
    if (m(t) !== t)
      throw Error(u(188));
  }
  function C(t) {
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
          if (i === l) return O(n), t;
          if (i === a) return O(n), e;
          i = i.sibling;
        }
        throw Error(u(188));
      }
      if (l.return !== a.return) l = n, a = i;
      else {
        for (var s = !1, r = n.child; r; ) {
          if (r === l) {
            s = !0, l = n, a = i;
            break;
          }
          if (r === a) {
            s = !0, a = n, l = i;
            break;
          }
          r = r.sibling;
        }
        if (!s) {
          for (r = i.child; r; ) {
            if (r === l) {
              s = !0, l = i, a = n;
              break;
            }
            if (r === a) {
              s = !0, a = i, l = n;
              break;
            }
            r = r.sibling;
          }
          if (!s) throw Error(u(189));
        }
      }
      if (l.alternate !== a) throw Error(u(190));
    }
    if (l.tag !== 3) throw Error(u(188));
    return l.stateNode.current === l ? t : e;
  }
  function z(t) {
    var e = t.tag;
    if (e === 5 || e === 26 || e === 27 || e === 6) return t;
    for (t = t.child; t !== null; ) {
      if (e = z(t), e !== null) return e;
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
  function D(t) {
    for (t = t.return; t !== null; ) {
      if (t.tag === 3 || t.tag === 5 || t.tag === 27) return t;
      t = t.return;
    }
    return null;
  }
  function Y(t) {
    var e = !1;
    for (t = t.return; t !== null && (t.tag === 4 && (e = !0), !(t.tag === 3 || t.tag === 5 || t.tag === 27)); )
      t = t.return;
    return e;
  }
  function q(t) {
    var e = [null, null], l = D(t);
    return l === null || B(
      e,
      t,
      l.child,
      { foundSelf: !1 }
    ), e;
  }
  function B(t, e, l, a) {
    for (; l !== null; ) {
      if (l === e) a.foundSelf = !0;
      else if (l.tag === 5 || l.tag === 27 || l.tag === 6) {
        if (a.foundSelf) return t[1] = l, !0;
        t[0] = l;
      } else if ((l.tag !== 22 || l.memoizedState === null) && B(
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
  function R(t) {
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
  var J = null, M = null;
  function Q(t, e, l) {
    return t === l ? !0 : t === e ? (J = t, !0) : !1;
  }
  function U(t, e, l) {
    return t === l ? (M = t, !1) : t === e ? (M !== null && (J = t), !0) : !1;
  }
  function k(t) {
    if (t === null) return null;
    do
      t = t === null ? null : t.return;
    while (t && t.tag !== 5 && t.tag !== 27 && t.tag !== 3);
    return t || null;
  }
  function st(t, e, l) {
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
  var F = Object.assign, it = Symbol.for("react.element"), Yt = Symbol.for("react.transitional.element"), wt = Symbol.for("react.portal"), Ut = Symbol.for("react.fragment"), Nt = Symbol.for("react.strict_mode"), ft = Symbol.for("react.profiler"), Z = Symbol.for("react.consumer"), et = Symbol.for("react.context"), L = Symbol.for("react.forward_ref"), I = Symbol.for("react.suspense"), lt = Symbol.for("react.suspense_list"), gt = Symbol.for("react.memo"), dt = Symbol.for("react.lazy"), ue = Symbol.for("react.activity"), _e = Symbol.for("react.legacy_hidden"), zl = Symbol.for("react.memo_cache_sentinel"), S = Symbol.for("react.view_transition"), G = Symbol.for("react.recoverable"), at = Symbol.iterator;
  function nt(t) {
    return t === null || typeof t != "object" ? null : (t = at && t[at] || t["@@iterator"], typeof t == "function" ? t : null);
  }
  var pt = Symbol.for("react.client.reference");
  function Tt(t) {
    if (t == null) return null;
    if (typeof t == "function")
      return t.$$typeof === pt ? null : t.displayName || t.name || null;
    if (typeof t == "string") return t;
    switch (t) {
      case Ut:
        return "Fragment";
      case ft:
        return "Profiler";
      case Nt:
        return "StrictMode";
      case I:
        return "Suspense";
      case lt:
        return "SuspenseList";
      case ue:
        return "Activity";
      case S:
        return "ViewTransition";
    }
    if (typeof t == "object")
      switch (t.$$typeof) {
        case wt:
          return "Portal";
        case et:
          return t.displayName || "Context";
        case Z:
          return (t._context.displayName || "Context") + ".Consumer";
        case L:
          var e = t.render;
          return t = t.displayName, t || (t = e.displayName || e.name || "", t = t !== "" ? "ForwardRef(" + t + ")" : "ForwardRef"), t;
        case gt:
          return e = t.displayName || null, e !== null ? e : Tt(t.type) || "Memo";
        case dt:
          e = t._payload, t = t._init;
          try {
            return Tt(t(e));
          } catch {
          }
      }
    return null;
  }
  var zt = Array.isArray, P = h.__CLIENT_INTERNALS_DO_NOT_USE_OR_WARN_USERS_THEY_CANNOT_UPGRADE, ot = c.__DOM_INTERNALS_DO_NOT_USE_OR_WARN_USERS_THEY_CANNOT_UPGRADE, Pe = {
    pending: !1,
    data: null,
    method: null,
    action: null
  }, Wn = [], Xl = -1;
  function Ge(t) {
    return { current: t };
  }
  function $t(t) {
    0 > Xl || (t.current = Wn[Xl], Wn[Xl] = null, Xl--);
  }
  function vt(t, e) {
    Xl++, Wn[Xl] = t.current, t.current = e;
  }
  var ee = Ge(null), tl = Ge(null), Ye = Ge(null), xt = Ge(null);
  function Zl(t, e) {
    switch (vt(Ye, e), vt(tl, t), vt(ee, null), e.nodeType) {
      case 9:
      case 11:
        t = (t = e.documentElement) && (t = t.namespaceURI) ? om(t) : 0;
        break;
      default:
        if (t = e.tagName, e = e.namespaceURI)
          e = om(e), t = rm(e, t);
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
    $t(ee), vt(ee, t);
  }
  function Kl() {
    $t(ee), $t(tl), $t(Ye);
  }
  function ka(t) {
    var e = t.memoizedState;
    e !== null && (Gn._currentValue = e.memoizedState, vt(xt, t)), e = ee.current;
    var l = rm(e, t.type);
    e !== l && (vt(tl, t), vt(ee, l));
  }
  function Ia(t) {
    tl.current === t && ($t(ee), $t(tl)), xt.current === t && ($t(xt), Gn._currentValue = Pe);
  }
  var Fn, $i;
  function ol(t) {
    if (Fn === void 0)
      try {
        throw Error();
      } catch (l) {
        var e = l.stack.trim().match(/\n( *(at )?)/);
        Fn = e && e[1] || "", $i = -1 < l.stack.indexOf(`
    at`) ? " (<anonymous>)" : -1 < l.stack.indexOf("@") ? "@unknown:0:0" : "";
      }
    return `
` + Fn + t + $i;
  }
  var Me = !1;
  function el(t, e) {
    if (!t || Me) return "";
    Me = !0;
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
                } catch (K) {
                  var E = K;
                }
                Reflect.construct(t, [], w);
              } else {
                try {
                  w.call();
                } catch (K) {
                  E = K;
                }
                w = !1;
                try {
                  var j = Object.getOwnPropertyDescriptor(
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
                  w && (j !== void 0 ? Object.defineProperty(t.prototype, "props", j) : delete t.prototype.props);
                }
              }
            } else {
              try {
                throw Error();
              } catch (K) {
                E = K;
              }
              (w = t()) && typeof w.catch == "function" && w.catch(function() {
              });
            }
          } catch (K) {
            if (K && E && typeof K.stack == "string")
              return [K.stack, E.stack];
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
      var i = a.DetermineComponentFrameRoot(), s = i[0], r = i[1];
      if (s && r) {
        var g = s.split(`
`), T = r.split(`
`);
        for (n = a = 0; a < g.length && !g[a].includes("DetermineComponentFrameRoot"); )
          a++;
        for (; n < T.length && !T[n].includes(
          "DetermineComponentFrameRoot"
        ); )
          n++;
        if (a === g.length || n === T.length)
          for (a = g.length - 1, n = T.length - 1; 1 <= a && 0 <= n && g[a] !== T[n]; )
            n--;
        for (; 1 <= a && 0 <= n; a--, n--)
          if (g[a] !== T[n]) {
            if (a !== 1 || n !== 1)
              do
                if (a--, n--, 0 > n || g[a] !== T[n]) {
                  var A = `
` + g[a].replace(" at new ", " at ");
                  return t.displayName && A.includes("<anonymous>") && (A = A.replace("<anonymous>", t.displayName)), A;
                }
              while (1 <= a && 0 <= n);
            break;
          }
      }
    } finally {
      Me = !1, Error.prepareStackTrace = l;
    }
    return (l = t ? t.displayName || t.name : "") ? ol(l) : "";
  }
  function Rs(t, e) {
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
  function $n(t) {
    try {
      var e = "", l = null;
      do
        e += Rs(t, l), l = t, t = t.return;
      while (t);
      return e;
    } catch (a) {
      return `
Error generating stack: ` + a.message + `
` + a.stack;
    }
  }
  var Wa = Object.prototype.hasOwnProperty, Fa = o.unstable_scheduleCallback, Pn = o.unstable_cancelCallback, Pi = o.unstable_shouldYield, tu = o.unstable_requestPaint, ve = o.unstable_now, Us = o.unstable_getCurrentPriorityLevel, eu = o.unstable_ImmediatePriority, lu = o.unstable_UserBlockingPriority, Ea = o.unstable_NormalPriority, Hs = o.unstable_LowPriority, au = o.unstable_IdlePriority, nu = o.log, $a = o.unstable_setDisableYieldValue, Ol = null, se = null;
  function Ve(t) {
    if (typeof nu == "function" && $a(t), se && typeof se.setStrictMode == "function")
      try {
        se.setStrictMode(Ol, t);
      } catch {
      }
  }
  var Pt = Math.clz32 ? Math.clz32 : Nl, xa = Math.log, ws = Math.LN2;
  function Nl(t) {
    return t >>>= 0, t === 0 ? 32 : 31 - (xa(t) / ws | 0) | 0;
  }
  var Jl = 256, Ta = 262144, kl = 4194304;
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
  function za(t, e, l) {
    var a = t.pendingLanes;
    if (a === 0) return 0;
    var n = 0, i = t.suspendedLanes, s = t.pingedLanes;
    t = t.warmLanes;
    var r = a & 134217727;
    return r !== 0 ? (a = r & ~i, a !== 0 ? n = rl(a) : (s &= r, s !== 0 ? n = rl(s) : l || (l = r & ~t, l !== 0 && (n = rl(l))))) : (r = a & ~i, r !== 0 ? n = rl(r) : s !== 0 ? n = rl(s) : l || (l = a & ~t, l !== 0 && (n = rl(l)))), n === 0 ? 0 : e !== 0 && e !== n && (e & i) === 0 && (i = n & -n, l = e & -e, i >= l || i === 32 && (l & 4194048) !== 0) ? e : n;
  }
  function y(t, e) {
    return (t.pendingLanes & ~(t.suspendedLanes & ~t.pingedLanes) & e) === 0;
  }
  function V(t, e) {
    (e & 8) !== 0 && (e |= e & 32);
    var l = t.entangledLanes;
    if (l !== 0)
      for (t = t.entanglements, l &= e; 0 < l; ) {
        var a = 31 - Pt(l), n = 1 << a;
        e |= t[a], l &= ~n;
      }
    return e;
  }
  function tt(t, e) {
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
    var t = kl;
    return kl <<= 1, (kl & 62914560) === 0 && (kl = 4194304), t;
  }
  function ll(t) {
    for (var e = [], l = 0; 31 > l; l++) e.push(t);
    return e;
  }
  function fl(t, e) {
    t.pendingLanes |= e, e !== 268435456 && (t.suspendedLanes = 0, t.pingedLanes = 0, t.warmLanes = 0);
  }
  function qs(t, e, l, a, n, i) {
    var s = t.pendingLanes;
    t.pendingLanes = l, t.suspendedLanes = 0, t.pingedLanes = 0, t.warmLanes = 0, t.expiredLanes &= l, t.entangledLanes &= l, t.errorRecoveryDisabledLanes &= l, t.shellSuspendCounter = 0;
    var r = t.entanglements, g = t.expirationTimes, T = t.hiddenUpdates;
    for (l = s & ~l; 0 < l; ) {
      var A = 31 - Pt(l), w = 1 << A;
      r[A] = 0, g[A] = -1;
      var E = T[A];
      if (E !== null)
        for (T[A] = null, A = 0; A < E.length; A++) {
          var j = E[A];
          j !== null && (j.lane &= -536870913);
        }
      l &= ~w;
    }
    a !== 0 && wr(t, a, 0), i !== 0 && n === 0 && t.tag !== 0 && (t.suspendedLanes |= i & ~(s & ~e));
  }
  function wr(t, e, l) {
    t.pendingLanes |= e, t.suspendedLanes &= ~e;
    var a = 31 - Pt(e);
    t.entangledLanes |= e, t.entanglements[a] = t.entanglements[a] | 1073741824 | l & 261930;
  }
  function qr(t, e) {
    var l = t.entangledLanes |= e;
    for (t = t.entanglements; l; ) {
      var a = 31 - Pt(l), n = 1 << a;
      n & e | t[a] & e && (t[a] |= e), l &= ~n;
    }
  }
  function Br(t, e) {
    var l = e & -e;
    return l = (l & 42) !== 0 ? 1 : Bs(l), (l & (t.suspendedLanes | e)) !== 0 ? 0 : l;
  }
  function Bs(t) {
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
  function Ls(t) {
    return t &= -t, 2 < t ? 8 < t ? (t & 134217727) !== 0 ? 32 : 268435456 : 8 : 2;
  }
  function Lr() {
    var t = ot.p;
    return t !== 0 ? t : (t = window.event, t === void 0 ? 32 : Jm(t.type));
  }
  function Gr(t, e) {
    var l = ot.p;
    try {
      return ot.p = t, e();
    } finally {
      ot.p = l;
    }
  }
  var jl = Math.random().toString(36).slice(2), ce = "__reactFiber$" + jl, xe = "__reactProps$" + jl, Pa = "__reactContainer$" + jl, Yr = "__reactEvents$" + jl, $g = "__reactListeners$" + jl, Pg = "__reactHandles$" + jl, Vr = "__reactResources$" + jl, ti = "__reactMarker$" + jl, iu = "__reactLoad$" + jl;
  function uu(t) {
    delete t[ce], delete t[xe], delete t[$g], delete t[Pg];
  }
  function Oa(t) {
    var e;
    if (e = t[ce]) return e;
    for (var l = t.parentNode; l; ) {
      if (e = l[Pa] || l[ce]) {
        if (l = e.alternate, e.child !== null || l !== null && l.child !== null)
          for (t = Nm(t); t !== null; ) {
            if (l = t[ce]) return l;
            t = Nm(t);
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
  function ei(t) {
    var e = t.tag;
    if (e === 5 || e === 26 || e === 27 || e === 6) return t.stateNode;
    throw Error(u(33));
  }
  function en(t) {
    var e = t[Vr];
    return e || (e = t[Vr] = { hoistableStyles: /* @__PURE__ */ new Map(), hoistableScripts: /* @__PURE__ */ new Map() }), e;
  }
  function le(t) {
    t[ti] = !0;
  }
  function Qr(t) {
    t[iu] = void 0;
  }
  var Xr = /* @__PURE__ */ new Set(), Zr = {};
  function Na(t, e) {
    ln(t, e), ln(t + "Capture", e);
  }
  function ln(t, e) {
    for (Zr[t] = e, t = 0; t < e.length; t++)
      Xr.add(e[t]);
  }
  var t0 = RegExp(
    "^[:A-Z_a-z\\u00C0-\\u00D6\\u00D8-\\u00F6\\u00F8-\\u02FF\\u0370-\\u037D\\u037F-\\u1FFF\\u200C-\\u200D\\u2070-\\u218F\\u2C00-\\u2FEF\\u3001-\\uD7FF\\uF900-\\uFDCF\\uFDF0-\\uFFFD][:A-Z_a-z\\u00C0-\\u00D6\\u00D8-\\u00F6\\u00F8-\\u02FF\\u0370-\\u037D\\u037F-\\u1FFF\\u200C-\\u200D\\u2070-\\u218F\\u2C00-\\u2FEF\\u3001-\\uD7FF\\uF900-\\uFDCF\\uFDF0-\\uFFFD\\-.0-9\\u00B7\\u0300-\\u036F\\u203F-\\u2040]*$"
  ), Kr = {}, Jr = {};
  function e0(t) {
    return Wa.call(Jr, t) ? !0 : Wa.call(Kr, t) ? !1 : t0.test(t) ? Jr[t] = !0 : (Kr[t] = !0, !1);
  }
  var jt = !1;
  function kr() {
    var t = jt;
    return jt = !1, t;
  }
  function su(t, e, l) {
    if (e0(e))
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
  function cu(t, e, l) {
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
  function Ir(t) {
    var e = t.type;
    return (t = t.nodeName) && t.toLowerCase() === "input" && (e === "checkbox" || e === "radio");
  }
  function l0(t, e, l) {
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
        set: function(s) {
          l = "" + s, i.call(this, s);
        }
      }), Object.defineProperty(t, e, {
        enumerable: a.enumerable
      }), {
        getValue: function() {
          return l;
        },
        setValue: function(s) {
          l = "" + s;
        },
        stopTracking: function() {
          t._valueTracker = null, delete t[e];
        }
      };
    }
  }
  function Gs(t) {
    if (!t._valueTracker) {
      var e = Ir(t) ? "checked" : "value";
      t._valueTracker = l0(
        t,
        e,
        "" + t[e]
      );
    }
  }
  function Wr(t) {
    if (!t) return !1;
    var e = t._valueTracker;
    if (!e) return !0;
    var l = e.getValue(), a = "";
    return t && (a = Ir(t) ? t.checked ? "true" : "false" : t.value), t = a, t !== l ? (e.setValue(t), !0) : !1;
  }
  var a0 = /[\n"\\]/g;
  function Qe(t) {
    return t.replace(
      a0,
      function(e) {
        return "\\" + e.charCodeAt(0).toString(16) + " ";
      }
    );
  }
  function Ys(t, e, l, a, n, i, s, r) {
    t.name = "", s != null && typeof s != "function" && typeof s != "symbol" && typeof s != "boolean" ? t.type = s : t.removeAttribute("type"), e != null ? s === "number" ? (e === 0 && t.value === "" || t.value != e) && (t.value = "" + Ce(e)) : t.value !== "" + Ce(e) && (t.value = "" + Ce(e)) : s !== "submit" && s !== "reset" || t.removeAttribute("value"), e != null ? s === "number" && t.value == e ? Vs(t, Ce(t.value)) : Vs(t, Ce(e)) : l != null ? Vs(t, Ce(l)) : a != null && t.removeAttribute("value"), n == null && i != null && (t.defaultChecked = !!i), n != null && (t.checked = n && typeof n != "function" && typeof n != "symbol"), r != null && typeof r != "function" && typeof r != "symbol" && typeof r != "boolean" ? t.name = "" + Ce(r) : t.removeAttribute("name");
  }
  function Fr(t, e, l, a, n, i, s, r) {
    if (i != null && typeof i != "function" && typeof i != "symbol" && typeof i != "boolean" && (t.type = i), e != null || l != null) {
      if (!(i !== "submit" && i !== "reset" || e != null)) {
        Gs(t);
        return;
      }
      l = l != null ? "" + Ce(l) : "", e = e != null ? "" + Ce(e) : l, r || e === t.value || (t.value = e), t.defaultValue = e;
    }
    a = a ?? n, a = typeof a != "function" && typeof a != "symbol" && !!a, t.checked = r ? t.checked : !!a, t.defaultChecked = !!a, s != null && typeof s != "function" && typeof s != "symbol" && typeof s != "boolean" && (t.name = s), Gs(t);
  }
  function Vs(t, e) {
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
  function $r(t, e, l) {
    if (e != null && (e = "" + Ce(e), e !== t.value && (t.value = e), l == null)) {
      t.defaultValue !== e && (t.defaultValue = e);
      return;
    }
    t.defaultValue = l != null ? "" + Ce(l) : "";
  }
  function Pr(t, e, l, a) {
    if (e == null) {
      if (a != null) {
        if (l != null) throw Error(u(92));
        if (zt(a)) {
          if (1 < a.length) throw Error(u(93));
          a = a[0];
        }
        l = a;
      }
      l == null && (l = ""), e = l;
    }
    l = Ce(e), t.defaultValue = l, a = t.textContent, a === l && a !== "" && a !== null && (t.value = a), Gs(t);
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
  var n0 = new Set(
    "animationIterationCount aspectRatio borderImageOutset borderImageSlice borderImageWidth boxFlex boxFlexGroup boxOrdinalGroup columnCount columns flex flexGrow flexPositive flexShrink flexNegative flexOrder gridArea gridRow gridRowEnd gridRowSpan gridRowStart gridColumn gridColumnEnd gridColumnSpan gridColumnStart fontWeight lineClamp lineHeight opacity order orphans scale tabSize widows zIndex zoom fillOpacity floodOpacity stopOpacity strokeDasharray strokeDashoffset strokeMiterlimit strokeOpacity strokeWidth MozAnimationIterationCount MozBoxFlex MozBoxFlexGroup MozLineClamp msAnimationIterationCount msFlex msZoom msFlexGrow msFlexNegative msFlexOrder msFlexPositive msFlexShrink msGridColumn msGridColumnSpan msGridRow msGridRowSpan WebkitAnimationIterationCount WebkitBoxFlex WebKitBoxFlexGroup WebkitBoxOrdinalGroup WebkitColumnCount WebkitColumns WebkitFlex WebkitFlexGrow WebkitFlexPositive WebkitFlexShrink WebkitLineClamp".split(
      " "
    )
  );
  function tf(t, e, l) {
    var a = e.indexOf("--") === 0;
    l == null || typeof l == "boolean" || l === "" ? a ? t.setProperty(e, "") : e === "float" ? t.cssFloat = "" : t[e] = "" : a ? t.setProperty(e, l) : typeof l != "number" || l === 0 || n0.has(e) ? e === "float" ? t.cssFloat = l : t[e] = ("" + l).trim() : t[e] = l + "px";
  }
  function ef(t, e, l) {
    if (e != null && typeof e != "object")
      throw Error(u(62));
    if (t = t.style, l != null) {
      for (var a in l)
        !l.hasOwnProperty(a) || e != null && e.hasOwnProperty(a) || (a.indexOf("--") === 0 ? t.setProperty(a, "") : a === "float" ? t.cssFloat = "" : t[a] = "", jt = !0);
      for (var n in e)
        a = e[n], e.hasOwnProperty(n) && l[n] !== a && (tf(t, n, a), jt = !0);
    } else
      for (var i in e)
        e.hasOwnProperty(i) && tf(t, i, e[i]);
  }
  function Qs(t) {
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
  var i0 = /* @__PURE__ */ new Map([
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
  ]), u0 = /^[\u0000-\u001F ]*j[\r\n\t]*a[\r\n\t]*v[\r\n\t]*a[\r\n\t]*s[\r\n\t]*c[\r\n\t]*r[\r\n\t]*i[\r\n\t]*p[\r\n\t]*t[\r\n\t]*:/i;
  function ou(t) {
    return u0.test("" + t) ? "javascript:throw new Error('React has blocked a javascript: URL as a security precaution.')" : t;
  }
  function dl() {
  }
  var Xs = null;
  function Zs(t) {
    return t = t.target || t.srcElement || window, t.correspondingUseElement && (t = t.correspondingUseElement), t.nodeType === 3 ? t.parentNode : t;
  }
  var un = null, sn = null;
  function lf(t) {
    var e = tn(t);
    if (e && (t = e.stateNode)) {
      var l = t[xe] || null;
      t: switch (t = e.stateNode, e.type) {
        case "input":
          if (Ys(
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
                Ys(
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
              a = l[e], a.form === t.form && Wr(a);
          }
          break t;
        case "textarea":
          $r(t, l.value, l.defaultValue);
          break t;
        case "select":
          e = l.value, e != null && an(t, !!l.multiple, e, !1);
      }
    }
  }
  var Ks = !1;
  function af(t, e, l) {
    if (Ks) return t(e, l);
    Ks = !0;
    try {
      var a = t(e);
      return a;
    } finally {
      if (Ks = !1, (un !== null || sn !== null) && (os(), un && (e = un, t = sn, sn = un = null, lf(e), t)))
        for (e = 0; e < t.length; e++) lf(t[e]);
    }
  }
  function li(t, e) {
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
  var Ml = !(typeof window > "u" || typeof window.document > "u" || typeof window.document.createElement > "u"), Js = !1;
  if (Ml)
    try {
      var ai = {};
      Object.defineProperty(ai, "passive", {
        get: function() {
          Js = !0;
        }
      }), window.addEventListener("test", ai, ai), window.removeEventListener("test", ai, ai);
    } catch {
      Js = !1;
    }
  var Il = null, ks = null, ru = null;
  function nf() {
    if (ru) return ru;
    var t, e = ks, l = e.length, a, n = "value" in Il ? Il.value : Il.textContent, i = n.length;
    for (t = 0; t < l && e[t] === n[t]; t++) ;
    var s = l - t;
    for (a = 1; a <= s && e[l - a] === n[i - a]; a++) ;
    return ru = n.slice(t, 1 < a ? 1 - a : void 0);
  }
  function fu(t) {
    var e = t.keyCode;
    return "charCode" in t ? (t = t.charCode, t === 0 && e === 13 && (t = 13)) : t = e, t === 10 && (t = 13), 32 <= t || t === 13 ? t : 0;
  }
  function du() {
    return !0;
  }
  function uf() {
    return !1;
  }
  function ye(t) {
    function e(l, a, n, i, s) {
      this._reactName = l, this._targetInst = n, this.type = a, this.nativeEvent = i, this.target = s, this.currentTarget = null;
      for (var r in t)
        t.hasOwnProperty(r) && (l = t[r], this[r] = l ? l(i) : i[r]);
      return this.isDefaultPrevented = (i.defaultPrevented != null ? i.defaultPrevented : i.returnValue === !1) ? du : uf, this.isPropagationStopped = uf, this;
    }
    return F(e.prototype, {
      preventDefault: function() {
        this.defaultPrevented = !0;
        var l = this.nativeEvent;
        l && (l.preventDefault ? l.preventDefault() : typeof l.returnValue != "unknown" && (l.returnValue = !1), this.isDefaultPrevented = du);
      },
      stopPropagation: function() {
        var l = this.nativeEvent;
        l && (l.stopPropagation ? l.stopPropagation() : typeof l.cancelBubble != "unknown" && (l.cancelBubble = !0), this.isPropagationStopped = du);
      },
      persist: function() {
      },
      isPersistent: du
    }), e;
  }
  var Wl = {
    eventPhase: 0,
    bubbles: 0,
    cancelable: 0,
    timeStamp: function(t) {
      return t.timeStamp || Date.now();
    },
    defaultPrevented: 0,
    isTrusted: 0
  }, hu = ye(Wl), ni = F({}, Wl, { view: 0, detail: 0 }), s0 = ye(ni), Is, Ws, ii, mu = F({}, ni, {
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
    getModifierState: $s,
    button: 0,
    buttons: 0,
    relatedTarget: function(t) {
      return t.relatedTarget === void 0 ? t.fromElement === t.srcElement ? t.toElement : t.fromElement : t.relatedTarget;
    },
    movementX: function(t) {
      return "movementX" in t ? t.movementX : (t !== ii && (ii && t.type === "mousemove" ? (Is = t.screenX - ii.screenX, Ws = t.screenY - ii.screenY) : Ws = Is = 0, ii = t), Is);
    },
    movementY: function(t) {
      return "movementY" in t ? t.movementY : Ws;
    }
  }), sf = ye(mu), c0 = F({}, mu, { dataTransfer: 0 }), o0 = ye(c0), r0 = F({}, ni, { relatedTarget: 0 }), Fs = ye(r0), f0 = F({}, Wl, {
    animationName: 0,
    elapsedTime: 0,
    pseudoElement: 0
  }), d0 = ye(f0), h0 = F({}, Wl, {
    clipboardData: function(t) {
      return "clipboardData" in t ? t.clipboardData : window.clipboardData;
    }
  }), m0 = ye(h0), g0 = F({}, Wl, { data: 0 }), cf = ye(g0), v0 = {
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
  }, y0 = {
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
  }, p0 = {
    Alt: "altKey",
    Control: "ctrlKey",
    Meta: "metaKey",
    Shift: "shiftKey"
  };
  function S0(t) {
    var e = this.nativeEvent;
    return e.getModifierState ? e.getModifierState(t) : (t = p0[t]) ? !!e[t] : !1;
  }
  function $s() {
    return S0;
  }
  var b0 = F({}, ni, {
    key: function(t) {
      if (t.key) {
        var e = v0[t.key] || t.key;
        if (e !== "Unidentified") return e;
      }
      return t.type === "keypress" ? (t = fu(t), t === 13 ? "Enter" : String.fromCharCode(t)) : t.type === "keydown" || t.type === "keyup" ? y0[t.keyCode] || "Unidentified" : "";
    },
    code: 0,
    location: 0,
    ctrlKey: 0,
    shiftKey: 0,
    altKey: 0,
    metaKey: 0,
    repeat: 0,
    locale: 0,
    getModifierState: $s,
    charCode: function(t) {
      return t.type === "keypress" ? fu(t) : 0;
    },
    keyCode: function(t) {
      return t.type === "keydown" || t.type === "keyup" ? t.keyCode : 0;
    },
    which: function(t) {
      return t.type === "keypress" ? fu(t) : t.type === "keydown" || t.type === "keyup" ? t.keyCode : 0;
    }
  }), _0 = ye(b0), E0 = F({}, mu, {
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
  }), of = ye(E0), x0 = F({}, Wl, { submitter: 0 }), T0 = ye(x0), z0 = F({}, ni, {
    touches: 0,
    targetTouches: 0,
    changedTouches: 0,
    altKey: 0,
    metaKey: 0,
    ctrlKey: 0,
    shiftKey: 0,
    getModifierState: $s
  }), O0 = ye(z0), N0 = F({}, Wl, {
    propertyName: 0,
    elapsedTime: 0,
    pseudoElement: 0
  }), j0 = ye(N0), A0 = F({}, mu, {
    deltaX: function(t) {
      return "deltaX" in t ? t.deltaX : "wheelDeltaX" in t ? -t.wheelDeltaX : 0;
    },
    deltaY: function(t) {
      return "deltaY" in t ? t.deltaY : "wheelDeltaY" in t ? -t.wheelDeltaY : "wheelDelta" in t ? -t.wheelDelta : 0;
    },
    deltaZ: 0,
    deltaMode: 0
  }), M0 = ye(A0), C0 = F({}, Wl, {
    newState: 0,
    oldState: 0,
    source: 0
  }), D0 = ye(C0), R0 = [9, 13, 27, 32], Ps = Ml && "CompositionEvent" in window, ui = null;
  Ml && "documentMode" in document && (ui = document.documentMode);
  var U0 = Ml && "TextEvent" in window && !ui, rf = Ml && (!Ps || ui && 8 < ui && 11 >= ui), ff = " ", df = !1;
  function hf(t, e) {
    switch (t) {
      case "keyup":
        return R0.indexOf(e.keyCode) !== -1;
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
  function mf(t) {
    return t = t.detail, typeof t == "object" && "data" in t ? t.data : null;
  }
  var cn = !1;
  function H0(t, e) {
    switch (t) {
      case "compositionend":
        return mf(e);
      case "keypress":
        return e.which !== 32 ? null : (df = !0, ff);
      case "textInput":
        return t = e.data, t === ff && df ? null : t;
      default:
        return null;
    }
  }
  function w0(t, e) {
    if (cn)
      return t === "compositionend" || !Ps && hf(t, e) ? (t = nf(), ru = ks = Il = null, cn = !1, t) : null;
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
        return rf && e.locale !== "ko" ? null : e.data;
      default:
        return null;
    }
  }
  var q0 = {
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
  function gf(t) {
    var e = t && t.nodeName && t.nodeName.toLowerCase();
    return e === "input" ? !!q0[t.type] : e === "textarea";
  }
  function vf(t, e, l, a) {
    un ? sn ? sn.push(a) : sn = [a] : un = a, e = gs(e, "onChange"), 0 < e.length && (l = new hu(
      "onChange",
      "change",
      null,
      l,
      a
    ), t.push({ event: l, listeners: e }));
  }
  var si = null, ci = null;
  function B0(t) {
    am(t, 0);
  }
  function gu(t) {
    var e = ei(t);
    if (Wr(e)) return t;
  }
  function yf(t, e) {
    if (t === "change") return e;
  }
  var pf = !1;
  if (Ml) {
    var tc;
    if (Ml) {
      var ec = "oninput" in document;
      if (!ec) {
        var Sf = document.createElement("div");
        Sf.setAttribute("oninput", "return;"), ec = typeof Sf.oninput == "function";
      }
      tc = ec;
    } else tc = !1;
    pf = tc && (!document.documentMode || 9 < document.documentMode);
  }
  function bf() {
    si && (si.detachEvent("onpropertychange", _f), ci = si = null);
  }
  function _f(t) {
    if (t.propertyName === "value" && gu(ci)) {
      var e = [];
      vf(
        e,
        ci,
        t,
        Zs(t)
      ), af(B0, e);
    }
  }
  function L0(t, e, l) {
    t === "focusin" ? (bf(), si = e, ci = l, si.attachEvent("onpropertychange", _f)) : t === "focusout" && bf();
  }
  function G0(t) {
    if (t === "selectionchange" || t === "keyup" || t === "keydown")
      return gu(ci);
  }
  function Y0(t, e) {
    if (t === "click") return gu(e);
  }
  function V0(t, e) {
    if (t === "input" || t === "change")
      return gu(e);
  }
  function Q0(t, e) {
    return t === e && (t !== 0 || 1 / t === 1 / e) || t !== t && e !== e;
  }
  var De = typeof Object.is == "function" ? Object.is : Q0;
  function oi(t, e) {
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
  function lc(t) {
    if (t = t || (typeof document < "u" ? document : void 0), typeof t > "u") return null;
    try {
      return t.activeElement || t.body;
    } catch {
      return t.body;
    }
  }
  function Ef(t) {
    for (; t && t.firstChild; ) t = t.firstChild;
    return t;
  }
  function xf(t, e) {
    var l = Ef(t);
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
      l = Ef(l);
    }
  }
  function Tf(t, e) {
    return t && e ? t === e ? !0 : t && t.nodeType === 3 ? !1 : e && e.nodeType === 3 ? Tf(t, e.parentNode) : "contains" in t ? t.contains(e) : t.compareDocumentPosition ? !!(t.compareDocumentPosition(e) & 16) : !1 : !1;
  }
  function zf(t) {
    t = t != null && t.ownerDocument != null && t.ownerDocument.defaultView != null ? t.ownerDocument.defaultView : window;
    for (var e = lc(t.document); e instanceof t.HTMLIFrameElement; ) {
      try {
        var l = typeof e.contentWindow.location.href == "string";
      } catch {
        l = !1;
      }
      if (l) t = e.contentWindow;
      else break;
      e = lc(t.document);
    }
    return e;
  }
  function ac(t) {
    var e = t && t.nodeName && t.nodeName.toLowerCase();
    return e && (e === "input" && (t.type === "text" || t.type === "search" || t.type === "tel" || t.type === "url" || t.type === "password") || e === "textarea" || t.contentEditable === "true");
  }
  var X0 = Ml && "documentMode" in document && 11 >= document.documentMode, on = null, nc = null, ri = null, ic = !1;
  function Of(t, e, l) {
    var a = l.window === l ? l.document : l.nodeType === 9 ? l : l.ownerDocument;
    ic || on == null || on !== lc(a) || (a = on, "selectionStart" in a && ac(a) ? a = { start: a.selectionStart, end: a.selectionEnd } : (a = (a.ownerDocument && a.ownerDocument.defaultView || window).getSelection(), a = {
      anchorNode: a.anchorNode,
      anchorOffset: a.anchorOffset,
      focusNode: a.focusNode,
      focusOffset: a.focusOffset
    }), ri && oi(ri, a) || (ri = a, a = gs(nc, "onSelect"), 0 < a.length && (e = new hu(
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
  }, uc = {}, Nf = {};
  Ml && (Nf = document.createElement("div").style, "AnimationEvent" in window || (delete rn.animationend.animation, delete rn.animationiteration.animation, delete rn.animationstart.animation), "TransitionEvent" in window || delete rn.transitionend.transition);
  function Aa(t) {
    if (uc[t]) return uc[t];
    if (!rn[t]) return t;
    var e = rn[t], l;
    for (l in e)
      if (e.hasOwnProperty(l) && l in Nf)
        return uc[t] = e[l];
    return t;
  }
  var jf = Aa("animationend"), Af = Aa("animationiteration"), Mf = Aa("animationstart"), Z0 = Aa("transitionrun"), K0 = Aa("transitionstart"), J0 = Aa("transitioncancel"), Cf = Aa("transitionend"), Df = /* @__PURE__ */ new Map(), sc = "abort auxClick beforeToggle cancel canPlay canPlayThrough click close contextMenu copy cut drag dragEnd dragEnter dragExit dragLeave dragOver dragStart drop durationChange emptied encrypted ended error fullscreenChange fullscreenError gotPointerCapture input invalid keyDown keyPress keyUp load loadedData loadedMetadata loadStart lostPointerCapture mouseDown mouseMove mouseOut mouseOver mouseUp paste pause play playing pointerCancel pointerDown pointerMove pointerOut pointerOver pointerUp progress rateChange reset resize seeked seeking stalled submit suspend timeUpdate touchCancel touchEnd touchStart volumeChange scroll toggle touchMove waiting wheel".split(
    " "
  );
  sc.push("scrollEnd");
  function al(t, e) {
    Df.set(t, e), Na(e, [t]);
  }
  var k0 = 0;
  function Cl(t, e) {
    if (t.name != null && t.name !== "auto") return t.name;
    if (e.autoName !== null) return e.autoName;
    t = sl.identifierPrefix;
    var l = k0++;
    return t = "_" + t + "t_" + l.toString(32) + "_", e.autoName = t;
  }
  function Rf(t) {
    if (t == null || typeof t == "string")
      return t;
    var e = null, l = Mn;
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
  function Dl(t, e) {
    return t = Rf(t), e = Rf(e), e == null ? t === "auto" ? null : t : e === "auto" ? null : e;
  }
  var vu = typeof reportError == "function" ? reportError : function(t) {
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
  }, Xe = [], fn = 0, cc = 0;
  function yu() {
    for (var t = fn, e = cc = fn = 0; e < t; ) {
      var l = Xe[e];
      Xe[e++] = null;
      var a = Xe[e];
      Xe[e++] = null;
      var n = Xe[e];
      Xe[e++] = null;
      var i = Xe[e];
      if (Xe[e++] = null, a !== null && n !== null) {
        var s = a.pending;
        s === null ? n.next = n : (n.next = s.next, s.next = n), a.pending = n;
      }
      i !== 0 && Uf(l, n, i);
    }
  }
  function pu(t, e, l, a) {
    Xe[fn++] = t, Xe[fn++] = e, Xe[fn++] = l, Xe[fn++] = a, cc |= a, t.lanes |= a, t = t.alternate, t !== null && (t.lanes |= a);
  }
  function oc(t, e, l, a) {
    return pu(t, e, l, a), Su(t);
  }
  function Ma(t, e) {
    return pu(t, null, null, e), Su(t);
  }
  function Uf(t, e, l) {
    t.lanes |= l;
    var a = t.alternate;
    a !== null && (a.lanes |= l);
    for (var n = !1, i = t.return; i !== null; )
      i.childLanes |= l, a = i.alternate, a !== null && (a.childLanes |= l), i.tag === 22 && (t = i.stateNode, t === null || t._visibility & 1 || (n = !0)), t = i, i = i.return;
    return t.tag === 3 ? (i = t.stateNode, n && e !== null && (n = 31 - Pt(l), t = i.hiddenUpdates, a = t[n], a === null ? t[n] = [e] : a.push(e), e.lane = l | 536870912), i) : null;
  }
  function Su(t) {
    if (50 < Di)
      throw Di = 0, cs = null, Error(u(185));
    for (var e = t.return; e !== null; )
      t = e, e = t.return;
    return t.tag === 3 ? t.stateNode : null;
  }
  var dn = {};
  function I0(t, e, l, a) {
    this.tag = t, this.key = l, this.sibling = this.child = this.return = this.stateNode = this.type = this.elementType = null, this.index = 0, this.refCleanup = this.ref = null, this.pendingProps = e, this.dependencies = this.memoizedState = this.updateQueue = this.memoizedProps = null, this.mode = a, this.subtreeFlags = this.flags = 0, this.deletions = null, this.childLanes = this.lanes = 0, this.alternate = null;
  }
  function Te(t, e, l, a) {
    return new I0(t, e, l, a);
  }
  function rc(t) {
    return t = t.prototype, !(!t || !t.isReactComponent);
  }
  function Rl(t, e) {
    var l = t.alternate;
    return l === null ? (l = Te(
      t.tag,
      e,
      t.key,
      t.mode
    ), l.elementType = t.elementType, l.type = t.type, l.stateNode = t.stateNode, l.alternate = t, t.alternate = l) : (l.pendingProps = e, l.type = t.type, l.flags = 0, l.subtreeFlags = 0, l.deletions = null), l.flags = t.flags & 1206910976, l.childLanes = t.childLanes, l.lanes = t.lanes, l.child = t.child, l.memoizedProps = t.memoizedProps, l.memoizedState = t.memoizedState, l.updateQueue = t.updateQueue, e = t.dependencies, l.dependencies = e === null ? null : { lanes: e.lanes, firstContext: e.firstContext }, l.sibling = t.sibling, l.index = t.index, l.ref = t.ref, l.refCleanup = t.refCleanup, l;
  }
  function Hf(t, e) {
    t.flags &= 1206910978;
    var l = t.alternate;
    return l === null ? (t.childLanes = 0, t.lanes = e, t.child = null, t.subtreeFlags = 0, t.memoizedProps = null, t.memoizedState = null, t.updateQueue = null, t.dependencies = null, t.stateNode = null) : (t.childLanes = l.childLanes, t.lanes = l.lanes, t.child = l.child, t.subtreeFlags = 0, t.deletions = null, t.memoizedProps = l.memoizedProps, t.memoizedState = l.memoizedState, t.updateQueue = l.updateQueue, t.type = l.type, e = l.dependencies, t.dependencies = e === null ? null : {
      lanes: e.lanes,
      firstContext: e.firstContext
    }), t;
  }
  function bu(t, e, l, a, n, i) {
    var s = 0;
    if (a = t, typeof a == "function") rc(a) && (s = 1);
    else if (typeof a == "string")
      s = xy(
        t,
        l,
        ee.current
      ) ? 26 : t === "html" || t === "head" || t === "body" ? 27 : 5;
    else
      t: switch (a) {
        case ue:
          return t = Te(31, l, e, n), t.elementType = ue, t.lanes = i, t;
        case Ut:
          return Ca(l.children, n, i, e);
        case Nt:
          s = 8, n |= 24;
          break;
        case ft:
          return t = Te(12, l, e, n | 2), t.elementType = ft, t.lanes = i, t;
        case I:
          return t = Te(13, l, e, n), t.elementType = I, t.lanes = i, t;
        case lt:
          return t = Te(19, l, e, n), t.elementType = lt, t.lanes = i, t;
        case _e:
        case S:
          return t = n | 32, t = Te(30, l, e, t), t.elementType = S, t.lanes = i, t.stateNode = {
            autoName: null,
            paired: null,
            clones: null,
            ref: null
          }, t;
        default:
          if (typeof a == "object" && a !== null)
            switch (a.$$typeof) {
              case et:
                s = 10;
                break t;
              case Z:
                s = 9;
                break t;
              case L:
                s = 11;
                break t;
              case gt:
                s = 14;
                break t;
              case dt:
                s = 16, a = null;
                break t;
            }
          s = 29, l = Error(
            u(130, t === null ? "null" : typeof t, "")
          ), a = null;
      }
    return e = Te(s, l, e, n), e.elementType = t, e.type = a, e.lanes = i, e;
  }
  function Ca(t, e, l, a) {
    return t = Te(7, t, a, e), t.lanes = l, t;
  }
  function fc(t, e, l) {
    return t = Te(6, t, null, e), t.lanes = l, t;
  }
  function wf(t) {
    var e = Te(18, null, null, 0);
    return e.stateNode = t, e;
  }
  function dc(t, e, l) {
    return e = Te(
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
  var qf = /* @__PURE__ */ new WeakMap();
  function Ze(t, e) {
    if (typeof t == "object" && t !== null) {
      var l = qf.get(t);
      return l !== void 0 ? l : (e = {
        value: t,
        source: e,
        stack: $n(e)
      }, qf.set(t, e), e);
    }
    return {
      value: t,
      source: e,
      stack: $n(e)
    };
  }
  var hn = [], mn = 0, _u = null, fi = 0, Ke = [], Je = 0, Fl = null, hl = 1, ml = "";
  function Ul(t, e) {
    hn[mn++] = fi, hn[mn++] = _u, _u = t, fi = e;
  }
  function Bf(t, e, l) {
    Ke[Je++] = hl, Ke[Je++] = ml, Ke[Je++] = Fl, Fl = t;
    var a = hl;
    t = ml;
    var n = 32 - Pt(a) - 1;
    a &= ~(1 << n), l += 1;
    var i = 32 - Pt(e) + n;
    if (30 < i) {
      var s = n - n % 5;
      i = (a & (1 << s) - 1).toString(32), a >>= s, n -= s, hl = 1 << 32 - Pt(e) + n | l << n | a, ml = i + t;
    } else
      hl = 1 << i | l << n | a, ml = t;
  }
  function Eu(t) {
    t.return !== null && (Ul(t, 1), Bf(t, 1, 0));
  }
  function hc(t) {
    for (; t === _u; )
      _u = hn[--mn], hn[mn] = null, fi = hn[--mn], hn[mn] = null;
    for (; t === Fl; )
      Fl = Ke[--Je], Ke[Je] = null, ml = Ke[--Je], Ke[Je] = null, hl = Ke[--Je], Ke[Je] = null;
  }
  function Lf(t, e) {
    Ke[Je++] = hl, Ke[Je++] = ml, Ke[Je++] = Fl, hl = e.id, ml = e.overflow, Fl = t;
  }
  var ae = null, Bt = null, yt = !1, $l = null, ke = !1, mc = Error(u(519));
  function Pl(t) {
    var e = Error(
      u(
        418,
        1 < arguments.length && arguments[1] !== void 0 && arguments[1] ? "text" : "HTML",
        ""
      )
    );
    throw di(Ze(e, t)), mc;
  }
  function Gf(t) {
    var e = t.stateNode, l = t.type, a = t.memoizedProps;
    switch (e[ce] = t, e[xe] = a, l) {
      case "dialog":
        bt("cancel", e), bt("close", e);
        break;
      case "iframe":
      case "object":
      case "embed":
        bt("load", e);
        break;
      case "video":
      case "audio":
        for (l = 0; l < Ui.length; l++)
          bt(Ui[l], e);
        break;
      case "source":
        bt("error", e);
        break;
      case "img":
      case "image":
      case "link":
        bt("error", e), bt("load", e);
        break;
      case "details":
        bt("toggle", e);
        break;
      case "input":
        bt("invalid", e), Fr(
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
        bt("invalid", e);
        break;
      case "textarea":
        bt("invalid", e), Pr(e, a.value, a.defaultValue, a.children);
    }
    l = a.children, typeof l != "string" && typeof l != "number" && typeof l != "bigint" || e.textContent === "" + l || a.suppressHydrationWarning === !0 || sm(e.textContent, l) ? (a.popover != null && (bt("beforetoggle", e), bt("toggle", e)), a.onScroll != null && bt("scroll", e), a.onScrollEnd != null && bt("scrollend", e), a.onClick != null && (e.onclick = dl), e = !0) : e = !1, e || Pl(t, !0);
  }
  function xu(t) {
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
    if (!yt) return xu(t), yt = !0, !1;
    var e = t.tag, l;
    if ((l = e !== 3 && e !== 27) && ((l = e === 5) && (l = t.type, l = !(l !== "form" && l !== "button") || Zo(t.type, t.memoizedProps)), l = !l), l && Bt && Pl(t), xu(t), e === 13) {
      if (t = t.memoizedState, t = t !== null ? t.dehydrated : null, !t) throw Error(u(317));
      Bt = Om(t);
    } else if (e === 31) {
      if (t = t.memoizedState, t = t !== null ? t.dehydrated : null, !t) throw Error(u(317));
      Bt = Om(t);
    } else
      e === 27 ? (e = Bt, ga(t.type) ? (t = tr, tr = null, Bt = t) : Bt = e) : Bt = ae ? We(t.stateNode.nextSibling) : null;
    return !0;
  }
  function Da() {
    Bt = ae = null, yt = !1;
  }
  function gc() {
    var t = $l;
    return t !== null && (Ne === null ? Ne = t : Ne.push.apply(
      Ne,
      t
    ), $l = null), t;
  }
  function di(t) {
    $l === null ? $l = [t] : $l.push(t);
  }
  var vc = Ge(null), Ra = null, Hl = null;
  function ta(t, e, l) {
    vt(vc, e._currentValue), e._currentValue = l;
  }
  function wl(t) {
    t._currentValue = vc.current, $t(vc);
  }
  function Tu(t, e, l) {
    for (; t !== null; ) {
      var a = t.alternate;
      if ((t.childLanes & e) !== e ? (t.childLanes |= e, a !== null && (a.childLanes |= e)) : a !== null && (a.childLanes & e) !== e && (a.childLanes |= e), t === l) break;
      t = t.return;
    }
  }
  function yc(t, e, l, a) {
    var n = t.child;
    for (n !== null && (n.return = t); n !== null; ) {
      var i = n.dependencies;
      if (i !== null) {
        var s = n.child;
        i = i.firstContext;
        t: for (; i !== null; ) {
          var r = i;
          i = n;
          for (var g = 0; g < e.length; g++)
            if (r.context === e[g]) {
              i.lanes |= l, r = i.alternate, r !== null && (r.lanes |= l), Tu(
                i.return,
                l,
                t
              ), a || (s = null);
              break t;
            }
          i = r.next;
        }
      } else if (n.tag === 18) {
        if (s = n.return, s === null) throw Error(u(341));
        s.lanes |= l, i = s.alternate, i !== null && (i.lanes |= l), Tu(s, l, t), s = null;
      } else
        n.tag === 13 && n.memoizedState !== null && n.memoizedState.dehydrated === null ? (n.lanes |= l, s = n.alternate, s !== null && (s.lanes |= l), Tu(
          n.return,
          l,
          t
        ), s = n.child, s = s !== null ? s.sibling : null) : s = n.child;
      if (s !== null) s.return = n;
      else
        for (s = n; s !== null; ) {
          if (s === t) {
            s = null;
            break;
          }
          if (n = s.sibling, n !== null) {
            n.return = s.return, s = n;
            break;
          }
          s = s.return;
        }
      n = s;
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
        var s = n.alternate;
        if (s === null) throw Error(u(387));
        if (s = s.memoizedProps, s !== null) {
          var r = n.type;
          De(n.pendingProps.value, s.value) || (t !== null ? t.push(r) : t = [r]);
        }
      } else if (n === xt.current) {
        if (s = n.alternate, s === null) throw Error(u(387));
        s.memoizedState.memoizedState !== n.memoizedState.memoizedState && (t !== null ? t.push(Gn) : t = [Gn]);
      }
      n = n.return;
    }
    return t !== null && yc(
      e,
      t,
      l,
      a
    ), e.flags |= 262144, t !== null;
  }
  function zu(t) {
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
    Ra = t, Hl = null, t = t.dependencies, t !== null && (t.firstContext = null);
  }
  function oe(t) {
    return Yf(Ra, t);
  }
  function Ou(t, e) {
    return Ra === null && Ha(t), Yf(t, e);
  }
  function Yf(t, e) {
    var l = e._currentValue;
    if (e = { context: e, memoizedValue: l, next: null }, Hl === null) {
      if (t === null) throw Error(u(308));
      Hl = e, t.dependencies = { lanes: 0, firstContext: e }, t.flags |= 524288;
    } else Hl = Hl.next = e;
    return l;
  }
  var W0 = typeof AbortController < "u" ? AbortController : function() {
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
  }, F0 = o.unstable_scheduleCallback, $0 = o.unstable_NormalPriority, kt = {
    $$typeof: et,
    Consumer: null,
    Provider: null,
    _currentValue: null,
    _currentValue2: null,
    _threadCount: 0
  };
  function pc() {
    return {
      controller: new W0(),
      data: /* @__PURE__ */ new Map(),
      refCount: 0
    };
  }
  function hi(t) {
    t.refCount--, t.refCount === 0 && F0($0, function() {
      t.controller.abort();
    });
  }
  function Vf(t, e) {
    if ((t.pendingLanes & 4194048) !== 0) {
      var l = t.transitionTypes;
      for (l === null && (l = t.transitionTypes = []), t = 0; t < e.length; t++) {
        var a = e[t];
        l.indexOf(a) === -1 && l.push(a);
      }
    }
  }
  var mi = null;
  function P0(t) {
    var e = t.transitionTypes;
    return t.transitionTypes = null, e;
  }
  var gi = null, Sc = 0, wa = 0, vn = null;
  function tv(t, e) {
    if (gi === null) {
      var l = gi = [];
      Sc = 0, wa = wo(), vn = {
        status: "pending",
        value: void 0,
        then: function(a) {
          l.push(a);
        }
      };
    }
    return Sc++, e.then(Qf, Qf), e;
  }
  function Qf() {
    if (--Sc === 0 && (mi = null, gi !== null)) {
      vn !== null && (vn.status = "fulfilled");
      var t = gi;
      gi = null, wa = 0, vn = null;
      for (var e = 0; e < t.length; e++) (0, t[e])();
    }
  }
  function ev(t, e) {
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
  var Xf = P.S;
  P.S = function(t, e) {
    if (wh = ve(), typeof e == "object" && e !== null && typeof e.then == "function" && tv(t, e), mi !== null)
      for (var l = Un; l !== null; )
        Vf(l, mi), l = l.next;
    if (l = t.types, l !== null) {
      for (var a = Un; a !== null; )
        Vf(a, l), a = a.next;
      if (wa !== 0) {
        a = mi, a === null && (a = mi = []);
        for (var n = 0; n < l.length; n++) {
          var i = l[n];
          a.indexOf(i) === -1 && a.push(i);
        }
      }
    }
    Xf !== null && Xf(t, e);
  };
  var qa = Ge(null);
  function bc() {
    var t = qa.current;
    return t !== null ? t : qt.pooledCache;
  }
  function Nu(t, e) {
    e === null ? vt(qa, qa.current) : vt(qa, e.pool);
  }
  function Zf() {
    var t = bc();
    return t === null ? null : { parent: kt._currentValue, pool: t };
  }
  var yn = Error(u(460)), _c = Error(u(474)), ju = Error(u(542)), Au = { then: function() {
  } };
  function Kf(t) {
    return t = t.status, t === "fulfilled" || t === "rejected";
  }
  function Jf(t, e, l) {
    switch (l = t[l], l === void 0 ? t.push(e) : l !== e && (e.then(dl, dl), e = l), e.status) {
      case "fulfilled":
        return e.value;
      case "rejected":
        throw t = e.reason, If(t), t === void 0 && !("reason" in e) ? Error(u(600)) : t;
      default:
        if (typeof e.status == "string") e.then(dl, dl);
        else {
          if (t = qt, t !== null && 100 < t.shellSuspendCounter)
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
            throw t = e.reason, If(t), t;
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
  function kf() {
    if (La === null) throw Error(u(459));
    var t = La;
    return La = null, t;
  }
  function If(t) {
    if (t === yn || t === ju)
      throw Error(u(483));
  }
  var pn = null, vi = 0;
  function Mu(t) {
    var e = vi;
    return vi += 1, pn === null && (pn = []), Jf(pn, t, e);
  }
  function ea(t, e) {
    e = e.props.ref, t.ref = e !== void 0 ? e : null;
  }
  function Cu(t, e) {
    throw e.$$typeof === it ? Error(u(525)) : (t = Object.prototype.toString.call(e), Error(
      u(
        31,
        t === "[object Object]" ? "object with keys {" + Object.keys(e).join(", ") + "}" : t
      )
    ));
  }
  function Wf(t) {
    function e(x, b) {
      if (t) {
        var N = x.deletions;
        N === null ? (x.deletions = [b], x.flags |= 16) : N.push(b);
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
      return x = Rl(x, b), x.index = 0, x.sibling = null, x;
    }
    function i(x, b, N) {
      return x.index = N, t ? (N = x.alternate, N !== null ? (N = N.index, N < b ? (x.flags |= 2, b) : N) : (x.flags |= 134217730, b)) : (x.flags |= 1048576, b);
    }
    function s(x) {
      return t && x.alternate === null && (x.flags |= 134217730), x;
    }
    function r(x, b, N, H) {
      return b === null || b.tag !== 6 ? (b = fc(N, x.mode, H), b.return = x, b) : (b = n(b, N), b.return = x, b);
    }
    function g(x, b, N, H) {
      var W = N.type;
      return W === Ut ? (x = A(
        x,
        b,
        N.props.children,
        H,
        N.key
      ), ea(x, N), x) : b !== null && (b.elementType === W || typeof W == "object" && W !== null && W.$$typeof === dt && Ba(W) === b.type) ? (b = n(b, N.props), ea(b, N), b.return = x, b) : (b = bu(
        N.type,
        N.key,
        N.props,
        null,
        x.mode,
        H
      ), ea(b, N), b.return = x, b);
    }
    function T(x, b, N, H) {
      return b === null || b.tag !== 4 || b.stateNode.containerInfo !== N.containerInfo || b.stateNode.implementation !== N.implementation ? (b = dc(N, x.mode, H), b.return = x, b) : (b = n(b, N.children || []), b.return = x, b);
    }
    function A(x, b, N, H, W) {
      return b === null || b.tag !== 7 ? (b = Ca(
        N,
        x.mode,
        H,
        W
      ), b.return = x, b) : (b = n(b, N), b.return = x, b);
    }
    function w(x, b, N) {
      if (typeof b == "string" && b !== "" || typeof b == "number" || typeof b == "bigint")
        return b = fc(
          "" + b,
          x.mode,
          N
        ), b.return = x, b;
      if (typeof b == "object" && b !== null) {
        switch (b.$$typeof) {
          case Yt:
            return N = bu(
              b.type,
              b.key,
              b.props,
              null,
              x.mode,
              N
            ), ea(N, b), N.return = x, N;
          case wt:
            return b = dc(
              b,
              x.mode,
              N
            ), b.return = x, b;
          case dt:
            return b = Ba(b), w(x, b, N);
        }
        if (zt(b) || nt(b))
          return b = Ca(
            b,
            x.mode,
            N,
            null
          ), b.return = x, b;
        if (typeof b.then == "function")
          return w(x, Mu(b), N);
        if (b.$$typeof === et)
          return w(
            x,
            Ou(x, b),
            N
          );
        Cu(x, b);
      }
      return null;
    }
    function E(x, b, N, H) {
      var W = b !== null ? b.key : null;
      if (typeof N == "string" && N !== "" || typeof N == "number" || typeof N == "bigint")
        return W !== null ? null : r(x, b, "" + N, H);
      if (typeof N == "object" && N !== null) {
        switch (N.$$typeof) {
          case Yt:
            return N.key === W ? g(x, b, N, H) : null;
          case wt:
            return N.key === W ? T(x, b, N, H) : null;
          case dt:
            return N = Ba(N), E(x, b, N, H);
        }
        if (zt(N) || nt(N))
          return W !== null ? null : A(x, b, N, H, null);
        if (typeof N.then == "function")
          return E(
            x,
            b,
            Mu(N),
            H
          );
        if (N.$$typeof === et)
          return E(
            x,
            b,
            Ou(x, N),
            H
          );
        Cu(x, N);
      }
      return null;
    }
    function j(x, b, N, H, W) {
      if (typeof H == "string" && H !== "" || typeof H == "number" || typeof H == "bigint")
        return x = x.get(N) || null, r(b, x, "" + H, W);
      if (typeof H == "object" && H !== null) {
        switch (H.$$typeof) {
          case Yt:
            return x = x.get(
              H.key === null ? N : H.key
            ) || null, g(b, x, H, W);
          case wt:
            return x = x.get(
              H.key === null ? N : H.key
            ) || null, T(b, x, H, W);
          case dt:
            return H = Ba(H), j(
              x,
              b,
              N,
              H,
              W
            );
        }
        if (zt(H) || nt(H))
          return x = x.get(N) || null, A(b, x, H, W, null);
        if (typeof H.then == "function")
          return j(
            x,
            b,
            N,
            Mu(H),
            W
          );
        if (H.$$typeof === et)
          return j(
            x,
            b,
            N,
            Ou(b, H),
            W
          );
        Cu(b, H);
      }
      return null;
    }
    function K(x, b, N, H) {
      for (var W = null, Et = null, ut = b, ct = b = 0, Ft = null; ut !== null && ct < N.length; ct++) {
        ut.index > ct ? (Ft = ut, ut = null) : Ft = ut.sibling;
        var Ot = E(
          x,
          ut,
          N[ct],
          H
        );
        if (Ot === null) {
          ut === null && (ut = Ft);
          break;
        }
        t && ut && Ot.alternate === null && e(x, ut), b = i(Ot, b, ct), Et === null ? W = Ot : Et.sibling = Ot, Et = Ot, ut = Ft;
      }
      if (ct === N.length)
        return l(x, ut), yt && Ul(x, ct), W;
      if (ut === null) {
        for (; ct < N.length; ct++)
          ut = w(x, N[ct], H), ut !== null && (b = i(
            ut,
            b,
            ct
          ), Et === null ? W = ut : Et.sibling = ut, Et = ut);
        return yt && Ul(x, ct), W;
      }
      for (ut = a(ut); ct < N.length; ct++)
        Ft = j(
          ut,
          x,
          ct,
          N[ct],
          H
        ), Ft !== null && (t && (Ot = Ft.alternate, Ot !== null && ut.delete(Ot.key === null ? ct : Ot.key)), b = i(
          Ft,
          b,
          ct
        ), Et === null ? W = Ft : Et.sibling = Ft, Et = Ft);
      return t && ut.forEach(function(ba) {
        return e(x, ba);
      }), yt && Ul(x, ct), W;
    }
    function $(x, b, N, H) {
      if (N == null) throw Error(u(151));
      for (var W = null, Et = null, ut = b, ct = b = 0, Ft = null, Ot = N.next(); ut !== null && !Ot.done; ct++, Ot = N.next()) {
        ut.index > ct ? (Ft = ut, ut = null) : Ft = ut.sibling;
        var ba = E(x, ut, Ot.value, H);
        if (ba === null) {
          ut === null && (ut = Ft);
          break;
        }
        t && ut && ba.alternate === null && e(x, ut), b = i(ba, b, ct), Et === null ? W = ba : Et.sibling = ba, Et = ba, ut = Ft;
      }
      if (Ot.done)
        return l(x, ut), yt && Ul(x, ct), W;
      if (ut === null) {
        for (; !Ot.done; ct++, Ot = N.next())
          Ot = w(x, Ot.value, H), Ot !== null && (b = i(Ot, b, ct), Et === null ? W = Ot : Et.sibling = Ot, Et = Ot);
        return yt && Ul(x, ct), W;
      }
      for (ut = a(ut); !Ot.done; ct++, Ot = N.next())
        Ot = j(ut, x, ct, Ot.value, H), Ot !== null && (t && (Ft = Ot.alternate, Ft !== null && ut.delete(
          Ft.key === null ? ct : Ft.key
        )), b = i(Ot, b, ct), Et === null ? W = Ot : Et.sibling = Ot, Et = Ot);
      return t && ut.forEach(function(Hy) {
        return e(x, Hy);
      }), yt && Ul(x, ct), W;
    }
    function mt(x, b, N, H) {
      if (typeof N == "object" && N !== null && N.type === Ut && N.key === null && N.props.ref === void 0 && (N = N.props.children), typeof N == "object" && N !== null) {
        switch (N.$$typeof) {
          case Yt:
            t: {
              for (var W = N.key; b !== null; ) {
                if (b.key === W) {
                  if (W = N.type, W === Ut) {
                    if (b.tag === 7) {
                      l(
                        x,
                        b.sibling
                      ), H = n(
                        b,
                        N.props.children
                      ), ea(H, N), H.return = x, x = H;
                      break t;
                    }
                  } else if (b.elementType === W || typeof W == "object" && W !== null && W.$$typeof === dt && Ba(W) === b.type) {
                    l(
                      x,
                      b.sibling
                    ), H = n(b, N.props), ea(H, N), H.return = x, x = H;
                    break t;
                  }
                  l(x, b);
                  break;
                } else e(x, b);
                b = b.sibling;
              }
              N.type === Ut ? (H = Ca(
                N.props.children,
                x.mode,
                H,
                N.key
              ), ea(H, N), H.return = x, x = H) : (H = bu(
                N.type,
                N.key,
                N.props,
                null,
                x.mode,
                H
              ), ea(H, N), H.return = x, x = H);
            }
            return s(x);
          case wt:
            t: {
              for (W = N.key; b !== null; ) {
                if (b.key === W)
                  if (b.tag === 4 && b.stateNode.containerInfo === N.containerInfo && b.stateNode.implementation === N.implementation) {
                    l(
                      x,
                      b.sibling
                    ), H = n(b, N.children || []), H.return = x, x = H;
                    break t;
                  } else {
                    l(x, b);
                    break;
                  }
                else e(x, b);
                b = b.sibling;
              }
              H = dc(N, x.mode, H), H.return = x, x = H;
            }
            return s(x);
          case dt:
            return N = Ba(N), mt(
              x,
              b,
              N,
              H
            );
        }
        if (zt(N))
          return K(
            x,
            b,
            N,
            H
          );
        if (nt(N)) {
          if (W = nt(N), typeof W != "function") throw Error(u(150));
          return N = W.call(N), $(
            x,
            b,
            N,
            H
          );
        }
        if (typeof N.then == "function")
          return mt(
            x,
            b,
            Mu(N),
            H
          );
        if (N.$$typeof === et)
          return mt(
            x,
            b,
            Ou(x, N),
            H
          );
        Cu(x, N);
      }
      return typeof N == "string" && N !== "" || typeof N == "number" || typeof N == "bigint" ? (N = "" + N, b !== null && b.tag === 6 ? (l(x, b.sibling), H = n(b, N), H.return = x, x = H) : (l(x, b), H = fc(N, x.mode, H), H.return = x, x = H), s(x)) : l(x, b);
    }
    return function(x, b, N, H) {
      try {
        vi = 0;
        var W = mt(
          x,
          b,
          N,
          H
        );
        return pn = null, W;
      } catch (ut) {
        if (ut === yn || ut === ju) throw ut;
        var Et = Te(29, ut, null, x.mode);
        return Et.lanes = H, Et.return = x, Et;
      } finally {
      }
    };
  }
  var Ga = Wf(!0), Ff = Wf(!1), la = !1;
  function Ec(t) {
    t.updateQueue = {
      baseState: t.memoizedState,
      firstBaseUpdate: null,
      lastBaseUpdate: null,
      shared: { pending: null, lanes: 0, hiddenCallbacks: null },
      callbacks: null
    };
  }
  function xc(t, e) {
    t = t.updateQueue, e.updateQueue === t && (e.updateQueue = {
      baseState: t.baseState,
      firstBaseUpdate: t.firstBaseUpdate,
      lastBaseUpdate: t.lastBaseUpdate,
      shared: t.shared,
      callbacks: null
    });
  }
  function aa(t) {
    return { lane: t, tag: 0, payload: null, callback: null, next: null };
  }
  function na(t, e, l) {
    var a = t.updateQueue;
    if (a === null) return null;
    if (a = a.shared, (At & 2) !== 0) {
      var n = a.pending;
      return n === null ? e.next = e : (e.next = n.next, n.next = e), a.pending = e, e = Su(t), Uf(t, null, l), e;
    }
    return pu(t, a, e, l), Su(t);
  }
  function yi(t, e, l) {
    if (e = e.updateQueue, e !== null && (e = e.shared, (l & 4194048) !== 0)) {
      var a = e.lanes;
      a &= t.pendingLanes, l |= a, e.lanes = l, qr(t, l);
    }
  }
  function Tc(t, e) {
    var l = t.updateQueue, a = t.alternate;
    if (a !== null && (a = a.updateQueue, l === a)) {
      var n = null, i = null;
      if (l = l.firstBaseUpdate, l !== null) {
        do {
          var s = {
            lane: l.lane,
            tag: l.tag,
            payload: l.payload,
            callback: null,
            next: null
          };
          i === null ? n = i = s : i = i.next = s, l = l.next;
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
  var zc = !1;
  function pi() {
    if (zc) {
      var t = vn;
      if (t !== null) throw t;
    }
  }
  function Si(t, e, l, a) {
    zc = !1;
    var n = t.updateQueue;
    la = !1;
    var i = n.firstBaseUpdate, s = n.lastBaseUpdate, r = n.shared.pending;
    if (r !== null) {
      n.shared.pending = null;
      var g = r, T = g.next;
      g.next = null, s === null ? i = T : s.next = T, s = g;
      var A = t.alternate;
      A !== null && (A = A.updateQueue, r = A.lastBaseUpdate, r !== s && (r === null ? A.firstBaseUpdate = T : r.next = T, A.lastBaseUpdate = g));
    }
    if (i !== null) {
      var w = n.baseState;
      s = 0, A = T = g = null, r = i;
      do {
        var E = r.lane & -536870913, j = E !== r.lane;
        if (j ? (_t & E) === E : (a & E) === E) {
          E !== 0 && E === wa && (zc = !0), A !== null && (A = A.next = {
            lane: 0,
            tag: r.tag,
            payload: r.payload,
            callback: null,
            next: null
          });
          t: {
            var K = t, $ = r;
            E = e;
            var mt = l;
            switch ($.tag) {
              case 1:
                if (K = $.payload, typeof K == "function") {
                  w = K.call(mt, w, E);
                  break t;
                }
                w = K;
                break t;
              case 3:
                K.flags = K.flags & -65537 | 128;
              case 0:
                if (K = $.payload, E = typeof K == "function" ? K.call(mt, w, E) : K, E == null) break t;
                w = F({}, w, E);
                break t;
              case 2:
                la = !0;
            }
          }
          E = r.callback, E !== null && (t.flags |= 64, j && (t.flags |= 8192), j = n.callbacks, j === null ? n.callbacks = [E] : j.push(E));
        } else
          j = {
            lane: E,
            tag: r.tag,
            payload: r.payload,
            callback: r.callback,
            next: null
          }, A === null ? (T = A = j, g = w) : A = A.next = j, s |= E;
        if (r = r.next, r === null) {
          if (r = n.shared.pending, r === null)
            break;
          j = r, r = j.next, j.next = null, n.lastBaseUpdate = j, n.shared.pending = null;
        }
      } while (!0);
      A === null && (g = w), n.baseState = g, n.firstBaseUpdate = T, n.lastBaseUpdate = A, i === null && (n.shared.lanes = 0), fa |= s, t.lanes = s, t.memoizedState = w;
    }
  }
  function $f(t, e) {
    if (typeof t != "function")
      throw Error(u(191, t));
    t.call(e);
  }
  function Pf(t, e) {
    var l = t.callbacks;
    if (l !== null)
      for (t.callbacks = null, t = 0; t < l.length; t++)
        $f(l[t], e);
  }
  var ia = Ge(null), Du = Ge(0);
  function td(t, e) {
    t = Yl, vt(Du, t), vt(ia, e), Yl = t | e.baseLanes;
  }
  function Oc() {
    vt(Du, Yl), vt(ia, ia.current);
  }
  function Nc() {
    Yl = Du.current, $t(ia), $t(Du);
  }
  var re = Ge(null), ge = null;
  function ua(t) {
    var e = t.alternate;
    vt(fe, fe.current & 1), vt(re, t), ge === null && (e === null || ia.current !== null || e.memoizedState !== null) && (ge = t);
  }
  function jc(t) {
    vt(fe, fe.current), vt(re, t), ge === null && (ge = t);
  }
  function ed(t) {
    t.tag === 22 ? (vt(fe, fe.current), vt(re, t), ge === null && (ge = t)) : sa();
  }
  function sa() {
    vt(fe, fe.current), vt(re, re.current);
  }
  function Re(t) {
    $t(re), ge === t && (ge = null), $t(fe);
  }
  var fe = Ge(0);
  function bi(t, e) {
    vt(re, re.current), vt(fe, e);
  }
  function Ac(t) {
    $t(fe), $t(re), ge === t && (ge = null);
  }
  function Ru(t) {
    for (var e = t; e !== null; ) {
      if (e.tag === 13) {
        var l = e.memoizedState;
        if (l !== null && (l = l.dehydrated, l === null || $o(l) || Po(l)))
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
  var ql = 0, ht = null, Ht = null, It = null, Uu = !1, Sn = !1, Ya = !1, Hu = 0, _i = 0, bn = null, lv = 0;
  function Xt() {
    throw Error(u(321));
  }
  function Mc(t, e) {
    if (e === null) return !1;
    for (var l = 0; l < e.length && l < t.length; l++)
      if (!De(t[l], e[l])) return !1;
    return !0;
  }
  function Cc(t, e, l, a, n, i) {
    return ql = i, ht = e, e.memoizedState = null, e.updateQueue = null, e.lanes = 0, P.H = t === null || t.memoizedState === null ? Bd : Ld, Ya = !1, i = l(a, n), Ya = !1, Sn && (i = ad(
      e,
      l,
      a,
      n
    )), ld(t), i;
  }
  function ld(t) {
    P.H = Vu;
    var e = Ht !== null && Ht.next !== null;
    if (ql = 0, It = Ht = ht = null, Uu = !1, _i = 0, bn = null, e) throw Error(u(300));
    t === null || Wt || (t = t.dependencies, t !== null && zu(t) && (Wt = !0));
  }
  function ad(t, e, l, a) {
    ht = t;
    var n = 0;
    do {
      if (Sn && (bn = null), _i = 0, Sn = !1, 25 <= n) throw Error(u(301));
      if (n += 1, It = Ht = null, t.updateQueue != null) {
        var i = t.updateQueue;
        i.lastEffect = null, i.events = null, i.stores = null, i.memoCache != null && (i.memoCache.index = 0);
      }
      P.H = rv, i = e(l, a);
    } while (Sn);
    return i;
  }
  function av() {
    var t = P.H, e = t.useState()[0];
    return e = typeof e.then == "function" ? Ei(e) : e, t = t.useState()[0], (Ht !== null ? Ht.memoizedState : null) !== t && (ht.flags |= 1024), e;
  }
  function Dc() {
    var t = Hu !== 0;
    return Hu = 0, t;
  }
  function Rc(t, e, l) {
    e.updateQueue = t.updateQueue, e.flags &= -2053, t.lanes &= ~l;
  }
  function Uc(t) {
    if (Uu) {
      for (t = t.memoizedState; t !== null; ) {
        var e = t.queue;
        e !== null && (e.pending = null), t = t.next;
      }
      Uu = !1;
    }
    ql = 0, It = Ht = ht = null, Sn = !1, _i = Hu = 0, bn = null;
  }
  function pe() {
    var t = {
      memoizedState: null,
      baseState: null,
      baseQueue: null,
      queue: null,
      next: null
    };
    return It === null ? ht.memoizedState = It = t : It = It.next = t, It;
  }
  function Kt() {
    if (Ht === null) {
      var t = ht.alternate;
      t = t !== null ? t.memoizedState : null;
    } else t = Ht.next;
    var e = It === null ? ht.memoizedState : It.next;
    if (e !== null)
      It = e, Ht = t;
    else {
      if (t === null)
        throw ht.alternate === null ? Error(u(467)) : Error(u(310));
      Ht = t, t = {
        memoizedState: Ht.memoizedState,
        baseState: Ht.baseState,
        baseQueue: Ht.baseQueue,
        queue: Ht.queue,
        next: null
      }, It === null ? ht.memoizedState = It = t : It = It.next = t;
    }
    return It;
  }
  function wu() {
    return { lastEffect: null, events: null, stores: null, memoCache: null };
  }
  function Ei(t) {
    var e = _i;
    return _i += 1, bn === null && (bn = []), t = Jf(bn, t, e), e = ht, (It === null ? e.memoizedState : It.next) === null && (e = e.alternate, P.H = e === null || e.memoizedState === null ? Bd : Ld), t;
  }
  function qu(t) {
    if (t !== null && typeof t == "object") {
      if (typeof t.then == "function") return Ei(t);
      if (t.$$typeof === G) return;
      if (t.$$typeof === et) return oe(t);
    }
    throw Error(u(438, String(t)));
  }
  function Hc(t) {
    var e = null, l = ht.updateQueue;
    if (l !== null && (e = l.memoCache), e == null) {
      var a = ht.alternate;
      a !== null && (a = a.updateQueue, a !== null && (a = a.memoCache, a != null && (e = {
        data: a.data.map(function(n) {
          return n.slice();
        }),
        index: 0
      })));
    }
    if (e == null && (e = { data: [], index: 0 }), l === null && (l = wu(), ht.updateQueue = l), l.memoCache = e, l = e.data[e.index], l === void 0)
      for (l = e.data[e.index] = Array(t), a = 0; a < t; a++)
        l[a] = zl;
    return e.index++, l;
  }
  function Bl(t, e) {
    return typeof e == "function" ? e(t) : e;
  }
  function Bu(t) {
    var e = Kt();
    return wc(e, Ht, t);
  }
  function wc(t, e, l) {
    var a = t.queue;
    if (a === null) throw Error(u(311));
    a.lastRenderedReducer = l;
    var n = t.baseQueue, i = a.pending;
    if (i !== null) {
      if (n !== null) {
        var s = n.next;
        n.next = i.next, i.next = s;
      }
      e.baseQueue = n = i, a.pending = null;
    }
    if (i = t.baseState, n === null) t.memoizedState = i;
    else {
      e = n.next;
      var r = s = null, g = null, T = e, A = !1;
      do {
        var w = T.lane & -536870913;
        if (w !== T.lane ? (_t & w) === w : (ql & w) === w) {
          var E = T.revertLane;
          if (E === 0)
            g !== null && (g = g.next = {
              lane: 0,
              revertLane: 0,
              gesture: null,
              action: T.action,
              hasEagerState: T.hasEagerState,
              eagerState: T.eagerState,
              next: null
            }), w === wa && (A = !0);
          else if ((ql & E) === E) {
            T = T.next, E === wa && (A = !0);
            continue;
          } else
            w = {
              lane: 0,
              revertLane: T.revertLane,
              gesture: null,
              action: T.action,
              hasEagerState: T.hasEagerState,
              eagerState: T.eagerState,
              next: null
            }, g === null ? (r = g = w, s = i) : g = g.next = w, ht.lanes |= E, fa |= E;
          w = T.action, Ya && l(i, w), i = T.hasEagerState ? T.eagerState : l(i, w);
        } else
          E = {
            lane: w,
            revertLane: T.revertLane,
            gesture: T.gesture,
            action: T.action,
            hasEagerState: T.hasEagerState,
            eagerState: T.eagerState,
            next: null
          }, g === null ? (r = g = E, s = i) : g = g.next = E, ht.lanes |= w, fa |= w;
        T = T.next;
      } while (T !== null && T !== e);
      if (g === null ? s = i : g.next = r, !De(i, t.memoizedState) && (Wt = !0, A && (l = vn, l !== null)))
        throw l;
      t.memoizedState = i, t.baseState = s, t.baseQueue = g, a.lastRenderedState = i;
    }
    return n === null && (a.lanes = 0), [t.memoizedState, a.dispatch];
  }
  function qc(t) {
    var e = Kt(), l = e.queue;
    if (l === null) throw Error(u(311));
    l.lastRenderedReducer = t;
    var a = l.dispatch, n = l.pending, i = e.memoizedState;
    if (n !== null) {
      l.pending = null;
      var s = n = n.next;
      do
        i = t(i, s.action), s = s.next;
      while (s !== n);
      De(i, e.memoizedState) || (Wt = !0), e.memoizedState = i, e.baseQueue === null && (e.baseState = i), l.lastRenderedState = i;
    }
    return [i, a];
  }
  function nd(t, e, l) {
    var a = ht, n = Kt(), i = yt;
    if (i) {
      if (l === void 0) throw Error(u(407));
      l = l();
    } else l = e();
    var s = !De(
      (Ht || n).memoizedState,
      l
    );
    if (s && (n.memoizedState = l, Wt = !0), n = n.queue, Gc(sd.bind(null, a, n, t), [
      t
    ]), t = n.getSnapshot !== e || s || It !== null && (It.memoizedState.tag & 1) !== 0, _n(
      t ? 9 : 8,
      { destroy: void 0 },
      ud.bind(null, a, n, l, e),
      null
    ), t) {
      if (a.flags |= 2048, qt === null) throw Error(u(349));
      i || (ql & 127) !== 0 || id(a, e, l);
    }
    return l;
  }
  function id(t, e, l) {
    t.flags |= 16384, t = { getSnapshot: e, value: l }, e = ht.updateQueue, e === null ? (e = wu(), ht.updateQueue = e, e.stores = [t]) : (l = e.stores, l === null ? e.stores = [t] : l.push(t));
  }
  function ud(t, e, l, a) {
    e.value = l, e.getSnapshot = a, cd(e) && od(t);
  }
  function sd(t, e, l) {
    return l(function() {
      cd(e) && od(t);
    });
  }
  function cd(t) {
    var e = t.getSnapshot;
    t = t.value;
    try {
      var l = e();
      return !De(t, l);
    } catch {
      return !0;
    }
  }
  function od(t) {
    var e = Ma(t, 2);
    e !== null && je(e, t, 2);
  }
  function Bc(t) {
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
      lastRenderedReducer: Bl,
      lastRenderedState: t
    }, e;
  }
  function rd(t, e, l, a) {
    return t.baseState = l, wc(
      t,
      Ht,
      typeof a == "function" ? a : Bl
    );
  }
  function nv(t, e, l, a, n) {
    if (Yu(t)) throw Error(u(485));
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
        then: function(s) {
          i.listeners.push(s);
        }
      };
      P.T !== null ? l(!0) : i.isTransition = !1, a(i), l = e.pending, l === null ? (i.next = e.pending = i, fd(e, i)) : (i.next = l.next, e.pending = l.next = i);
    }
  }
  function fd(t, e) {
    var l = e.action, a = e.payload, n = t.state;
    if (e.isTransition) {
      var i = P.T, s = {};
      s.types = i !== null ? i.types : null, P.T = s;
      try {
        var r = l(n, a), g = P.S;
        g !== null && g(s, r), dd(t, e, r);
      } catch (T) {
        Lc(t, e, T);
      } finally {
        i !== null && s.types !== null && (i.types = s.types), P.T = i;
      }
    } else
      try {
        i = l(n, a), dd(t, e, i);
      } catch (T) {
        Lc(t, e, T);
      }
  }
  function dd(t, e, l) {
    l !== null && typeof l == "object" && typeof l.then == "function" ? l.then(
      function(a) {
        hd(t, e, a);
      },
      function(a) {
        return Lc(t, e, a);
      }
    ) : hd(t, e, l);
  }
  function hd(t, e, l) {
    e.status = "fulfilled", e.value = l, md(e), t.state = l, e = t.pending, e !== null && (l = e.next, l === e ? t.pending = null : (l = l.next, e.next = l, fd(t, l)));
  }
  function Lc(t, e, l) {
    var a = t.pending;
    if (t.pending = null, a !== null) {
      a = a.next;
      do
        e.status = "rejected", e.reason = l, md(e), e = e.next;
      while (e !== a);
    }
    t.action = null;
  }
  function md(t) {
    t = t.listeners;
    for (var e = 0; e < t.length; e++) (0, t[e])();
  }
  function gd(t, e) {
    return e;
  }
  function vd(t, e) {
    if (yt) {
      var l = qt.formState;
      if (l !== null) {
        t: {
          var a = ht;
          if (yt) {
            if (Bt) {
              e: {
                for (var n = Bt, i = ke; n.nodeType !== 8; ) {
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
                Bt = We(
                  n.nextSibling
                ), a = n.data === "F!";
                break t;
              }
            }
            Pl(a);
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
      lastRenderedReducer: gd,
      lastRenderedState: e
    }, l.queue = a, l = Hd.bind(
      null,
      ht,
      a
    ), a.dispatch = l, a = Bc(!1), i = Zc.bind(
      null,
      ht,
      !1,
      a.queue
    ), a = pe(), n = {
      state: e,
      dispatch: null,
      action: t,
      pending: null
    }, a.queue = n, l = nv.bind(
      null,
      ht,
      n,
      i,
      l
    ), n.dispatch = l, a.memoizedState = t, [e, l, !1];
  }
  function yd(t) {
    var e = Kt();
    return pd(e, Ht, t);
  }
  function pd(t, e, l) {
    if (e = wc(
      t,
      e,
      gd
    )[0], t = Bu(Bl)[0], typeof e == "object" && e !== null && typeof e.then == "function")
      try {
        var a = Ei(e);
      } catch (s) {
        throw s === yn ? ju : s;
      }
    else a = e;
    e = Kt();
    var n = e.queue, i = n.dispatch;
    return l !== e.memoizedState && (ht.flags |= 2048, _n(
      9,
      { destroy: void 0 },
      iv.bind(null, n, l),
      null
    )), [a, i, t];
  }
  function iv(t, e) {
    t.action = e;
  }
  function Sd(t) {
    var e = Kt(), l = Ht;
    if (l !== null)
      return pd(e, l, t);
    Kt(), e = e.memoizedState, l = Kt();
    var a = l.queue.dispatch;
    return l.memoizedState = t, [e, a, !1];
  }
  function _n(t, e, l, a) {
    return t = { tag: t, create: l, deps: a, inst: e, next: null }, e = ht.updateQueue, e === null && (e = wu(), ht.updateQueue = e), l = e.lastEffect, l === null ? e.lastEffect = t.next = t : (a = l.next, l.next = t, t.next = a, e.lastEffect = t), t;
  }
  function bd() {
    return Kt().memoizedState;
  }
  function Lu(t, e, l, a) {
    var n = pe();
    ht.flags |= t, n.memoizedState = _n(
      1 | e,
      { destroy: void 0 },
      l,
      a === void 0 ? null : a
    );
  }
  function Gu(t, e, l, a) {
    var n = Kt();
    a = a === void 0 ? null : a;
    var i = n.memoizedState.inst;
    Ht !== null && a !== null && Mc(a, Ht.memoizedState.deps) ? n.memoizedState = _n(e, i, l, a) : (ht.flags |= t, n.memoizedState = _n(
      1 | e,
      i,
      l,
      a
    ));
  }
  function _d(t, e) {
    Lu(8390656, 8, t, e);
  }
  function Gc(t, e) {
    Gu(2048, 8, t, e);
  }
  function uv(t) {
    ht.flags |= 4;
    var e = ht.updateQueue;
    if (e === null)
      e = wu(), ht.updateQueue = e, e.events = [t];
    else {
      var l = e.events;
      l === null ? e.events = [t] : l.push(t);
    }
  }
  function Ed(t) {
    var e = Kt().memoizedState;
    return uv({ ref: e, nextImpl: t }), function() {
      if ((At & 2) !== 0) throw Error(u(440));
      return e.impl.apply(void 0, arguments);
    };
  }
  function xd(t, e) {
    return Gu(4, 2, t, e);
  }
  function Td(t, e) {
    return Gu(4, 4, t, e);
  }
  function zd(t, e) {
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
  function Od(t, e, l) {
    l = l != null ? l.concat([t]) : null, Gu(4, 4, zd.bind(null, e, t), l);
  }
  function Yc() {
  }
  function Nd(t, e) {
    var l = Kt();
    e = e === void 0 ? null : e;
    var a = l.memoizedState;
    return e !== null && Mc(e, a[1]) ? a[0] : (l.memoizedState = [t, e], t);
  }
  function jd(t, e) {
    var l = Kt();
    e = e === void 0 ? null : e;
    var a = l.memoizedState;
    if (e !== null && Mc(e, a[1]))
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
  function Vc(t, e, l) {
    return l === void 0 || (ql & 1073741824) !== 0 && (_t & 261930) === 0 ? t.memoizedState = e : (t.memoizedState = l, t = Bh(), ht.lanes |= t, fa |= t, l);
  }
  function Ad(t, e, l, a) {
    return De(l, e) ? l : ia.current !== null ? (t = Vc(t, l, a), De(t, e) || (Wt = !0), t) : (ql & 106) === 0 || (ql & 1073741824) !== 0 && (_t & 261930) === 0 ? (Wt = !0, t.memoizedState = l) : (t = Bh(), ht.lanes |= t, fa |= t, e);
  }
  function Md(t, e, l, a, n) {
    var i = ot.p;
    ot.p = i !== 0 && 8 > i ? i : 8;
    var s = P.T, r = {};
    r.types = s !== null ? s.types : null, P.T = r, Zc(t, !1, e, l);
    try {
      var g = n(), T = P.S;
      if (T !== null && T(r, g), g !== null && typeof g == "object" && typeof g.then == "function") {
        var A = ev(
          g,
          a
        );
        xi(
          t,
          e,
          A,
          qe(t)
        );
      } else
        xi(
          t,
          e,
          a,
          qe(t)
        );
    } catch (w) {
      xi(
        t,
        e,
        { then: function() {
        }, status: "rejected", reason: w },
        qe()
      );
    } finally {
      ot.p = i, s !== null && r.types !== null && (s.types = r.types), P.T = s;
    }
  }
  function sv() {
  }
  function Qc(t, e, l, a) {
    if (t.tag !== 5) throw Error(u(476));
    var n = Cd(t).queue;
    Md(
      t,
      n,
      e,
      Pe,
      l === null ? sv : function() {
        return Dd(t), l(a);
      }
    );
  }
  function Cd(t) {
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
        lastRenderedReducer: Bl,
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
        lastRenderedReducer: Bl,
        lastRenderedState: l
      },
      next: null
    }, t.memoizedState = e, t = t.alternate, t !== null && (t.memoizedState = e), e;
  }
  function Dd(t) {
    var e = Cd(t);
    e.next === null && (e = t.alternate.memoizedState), xi(
      t,
      e.next.queue,
      {},
      qe()
    );
  }
  function Xc() {
    return oe(Gn);
  }
  function Rd() {
    return Kt().memoizedState;
  }
  function Ud() {
    return Kt().memoizedState;
  }
  function cv(t) {
    for (var e = t.return; e !== null; ) {
      switch (e.tag) {
        case 24:
        case 3:
          var l = qe();
          t = aa(l);
          var a = na(e, t, l);
          a !== null && (je(a, e, l), yi(a, e, l)), e = { cache: pc() }, t.payload = e;
          return;
      }
      e = e.return;
    }
  }
  function ov(t, e, l) {
    var a = qe();
    l = {
      lane: a,
      revertLane: 0,
      gesture: null,
      action: l,
      hasEagerState: !1,
      eagerState: null,
      next: null
    }, Yu(t) ? wd(e, l) : (l = oc(t, e, l, a), l !== null && (je(l, t, a), qd(l, e, a)));
  }
  function Hd(t, e, l) {
    var a = qe();
    xi(t, e, l, a);
  }
  function xi(t, e, l, a) {
    var n = {
      lane: a,
      revertLane: 0,
      gesture: null,
      action: l,
      hasEagerState: !1,
      eagerState: null,
      next: null
    };
    if (Yu(t)) wd(e, n);
    else {
      var i = t.alternate;
      if (t.lanes === 0 && (i === null || i.lanes === 0) && (i = e.lastRenderedReducer, i !== null))
        try {
          var s = e.lastRenderedState, r = i(s, l);
          if (n.hasEagerState = !0, n.eagerState = r, De(r, s))
            return pu(t, e, n, 0), qt === null && yu(), !1;
        } catch {
        } finally {
        }
      if (l = oc(t, e, n, a), l !== null)
        return je(l, t, a), qd(l, e, a), !0;
    }
    return !1;
  }
  function Zc(t, e, l, a) {
    if (a = {
      lane: 2,
      revertLane: wo(),
      gesture: null,
      action: a,
      hasEagerState: !1,
      eagerState: null,
      next: null
    }, Yu(t)) {
      if (e) throw Error(u(479));
    } else
      e = oc(
        t,
        l,
        a,
        2
      ), e !== null && je(e, t, 2);
  }
  function Yu(t) {
    var e = t.alternate;
    return t === ht || e !== null && e === ht;
  }
  function wd(t, e) {
    Sn = Uu = !0;
    var l = t.pending;
    l === null ? e.next = e : (e.next = l.next, l.next = e), t.pending = e;
  }
  function qd(t, e, l) {
    if ((l & 4194048) !== 0) {
      var a = e.lanes;
      a &= t.pendingLanes, l |= a, e.lanes = l, qr(t, l);
    }
  }
  var Vu = {
    readContext: oe,
    use: qu,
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
  }, Bd = {
    readContext: oe,
    use: qu,
    useCallback: function(t, e) {
      return pe().memoizedState = [
        t,
        e === void 0 ? null : e
      ], t;
    },
    useContext: oe,
    useEffect: _d,
    useImperativeHandle: function(t, e, l) {
      l = l != null ? l.concat([t]) : null, Lu(
        4194308,
        4,
        zd.bind(null, e, t),
        l
      );
    },
    useLayoutEffect: function(t, e) {
      return Lu(4194308, 4, t, e);
    },
    useInsertionEffect: function(t, e) {
      Lu(4, 2, t, e);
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
      }, a.queue = t, t = t.dispatch = ov.bind(
        null,
        ht,
        t
      ), [a.memoizedState, t];
    },
    useRef: function(t) {
      var e = pe();
      return t = { current: t }, e.memoizedState = t;
    },
    useState: function(t) {
      t = Bc(t);
      var e = t.queue, l = Hd.bind(null, ht, e);
      return e.dispatch = l, [t.memoizedState, l];
    },
    useDebugValue: Yc,
    useDeferredValue: function(t, e) {
      var l = pe();
      return Vc(l, t, e);
    },
    useTransition: function() {
      var t = Bc(!1);
      return t = Md.bind(
        null,
        ht,
        t.queue,
        !0,
        !1
      ), pe().memoizedState = t, [!1, t];
    },
    useSyncExternalStore: function(t, e, l) {
      var a = ht, n = pe();
      if (yt) {
        if (l === void 0)
          throw Error(u(407));
        l = l();
      } else {
        if (l = e(), qt === null)
          throw Error(u(349));
        (_t & 127) !== 0 || id(a, e, l);
      }
      n.memoizedState = l;
      var i = { value: l, getSnapshot: e };
      return n.queue = i, _d(sd.bind(null, a, i, t), [
        t
      ]), a.flags |= 2048, _n(
        9,
        { destroy: void 0 },
        ud.bind(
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
      var t = pe(), e = qt.identifierPrefix;
      if (yt) {
        var l = ml, a = hl;
        l = (a & ~(1 << 32 - Pt(a) - 1)).toString(32) + l, e = "_" + e + "R_" + l, l = Hu++, 0 < l && (e += "H" + l.toString(32)), e += "_";
      } else
        l = lv++, e = "_" + e + "r_" + l.toString(32) + "_";
      return t.memoizedState = e;
    },
    useHostTransitionStatus: Xc,
    useFormState: vd,
    useActionState: vd,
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
      return e.queue = l, e = Zc.bind(
        null,
        ht,
        !0,
        l
      ), l.dispatch = e, [t, e];
    },
    useMemoCache: Hc,
    useCacheRefresh: function() {
      return pe().memoizedState = cv.bind(
        null,
        ht
      );
    },
    useEffectEvent: function(t) {
      var e = pe(), l = { impl: t };
      return e.memoizedState = l, function() {
        if ((At & 2) !== 0)
          throw Error(u(440));
        return l.impl.apply(void 0, arguments);
      };
    }
  }, Ld = {
    readContext: oe,
    use: qu,
    useCallback: Nd,
    useContext: oe,
    useEffect: Gc,
    useImperativeHandle: Od,
    useInsertionEffect: xd,
    useLayoutEffect: Td,
    useMemo: jd,
    useReducer: Bu,
    useRef: bd,
    useState: function() {
      return Bu(Bl);
    },
    useDebugValue: Yc,
    useDeferredValue: function(t, e) {
      var l = Kt();
      return Ad(
        l,
        Ht.memoizedState,
        t,
        e
      );
    },
    useTransition: function() {
      var t = Bu(Bl)[0], e = Kt().memoizedState;
      return [
        typeof t == "boolean" ? t : Ei(t),
        e
      ];
    },
    useSyncExternalStore: nd,
    useId: Rd,
    useHostTransitionStatus: Xc,
    useFormState: yd,
    useActionState: yd,
    useOptimistic: function(t, e) {
      var l = Kt();
      return rd(l, Ht, t, e);
    },
    useMemoCache: Hc,
    useCacheRefresh: Ud,
    useEffectEvent: Ed
  }, rv = {
    readContext: oe,
    use: qu,
    useCallback: Nd,
    useContext: oe,
    useEffect: Gc,
    useImperativeHandle: Od,
    useInsertionEffect: xd,
    useLayoutEffect: Td,
    useMemo: jd,
    useReducer: qc,
    useRef: bd,
    useState: function() {
      return qc(Bl);
    },
    useDebugValue: Yc,
    useDeferredValue: function(t, e) {
      var l = Kt();
      return Ht === null ? Vc(l, t, e) : Ad(
        l,
        Ht.memoizedState,
        t,
        e
      );
    },
    useTransition: function() {
      var t = qc(Bl)[0], e = Kt().memoizedState;
      return [
        typeof t == "boolean" ? t : Ei(t),
        e
      ];
    },
    useSyncExternalStore: nd,
    useId: Rd,
    useHostTransitionStatus: Xc,
    useFormState: Sd,
    useActionState: Sd,
    useOptimistic: function(t, e) {
      var l = Kt();
      return Ht !== null ? rd(l, Ht, t, e) : (l.baseState = t, [t, l.queue.dispatch]);
    },
    useMemoCache: Hc,
    useCacheRefresh: Ud,
    useEffectEvent: Ed
  };
  function Kc(t, e, l, a) {
    e = t.memoizedState, l = l(a, e), l = l == null ? e : F({}, e, l), t.memoizedState = l, t.lanes === 0 && (t.updateQueue.baseState = l);
  }
  var Jc = {
    enqueueSetState: function(t, e, l) {
      t = t._reactInternals;
      var a = qe(), n = aa(a);
      n.payload = e, l != null && (n.callback = l), e = na(t, n, a), e !== null && (je(e, t, a), yi(e, t, a));
    },
    enqueueReplaceState: function(t, e, l) {
      t = t._reactInternals;
      var a = qe(), n = aa(a);
      n.tag = 1, n.payload = e, l != null && (n.callback = l), e = na(t, n, a), e !== null && (je(e, t, a), yi(e, t, a));
    },
    enqueueForceUpdate: function(t, e) {
      t = t._reactInternals;
      var l = qe(), a = aa(l);
      a.tag = 2, e != null && (a.callback = e), e = na(t, a, l), e !== null && (je(e, t, l), yi(e, t, l));
    }
  };
  function Gd(t, e, l, a, n, i, s) {
    return t = t.stateNode, typeof t.shouldComponentUpdate == "function" ? t.shouldComponentUpdate(a, i, s) : e.prototype && e.prototype.isPureReactComponent ? !oi(l, a) || !oi(n, i) : !0;
  }
  function Yd(t, e, l, a) {
    t = e.state, typeof e.componentWillReceiveProps == "function" && e.componentWillReceiveProps(l, a), typeof e.UNSAFE_componentWillReceiveProps == "function" && e.UNSAFE_componentWillReceiveProps(l, a), e.state !== t && Jc.enqueueReplaceState(e, e.state, null);
  }
  function Va(t, e) {
    var l = e;
    if ("ref" in e) {
      l = {};
      for (var a in e)
        a !== "ref" && (l[a] = e[a]);
    }
    if (t = t.defaultProps) {
      l === e && (l = F({}, l));
      for (var n in t)
        l[n] === void 0 && (l[n] = t[n]);
    }
    return l;
  }
  function Vd(t) {
    vu(t);
  }
  function Qd(t) {
    console.error(t);
  }
  function Xd(t) {
    vu(t);
  }
  function Qu(t, e) {
    try {
      var l = t.onUncaughtError;
      l(e.value, { componentStack: e.stack });
    } catch (a) {
      setTimeout(function() {
        throw a;
      });
    }
  }
  function Zd(t, e, l) {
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
  function kc(t, e, l) {
    return l = aa(l), l.tag = 3, l.payload = { element: null }, l.callback = function() {
      Qu(t, e);
    }, l;
  }
  function Kd(t) {
    return t = aa(t), t.tag = 3, t;
  }
  function Jd(t, e, l, a) {
    var n = l.type.getDerivedStateFromError;
    if (typeof n == "function") {
      var i = a.value;
      t.payload = function() {
        return n(i);
      }, t.callback = function() {
        Zd(e, l, a);
      };
    }
    var s = l.stateNode;
    s !== null && typeof s.componentDidCatch == "function" && (t.callback = function() {
      Zd(e, l, a), typeof n != "function" && (da === null ? da = /* @__PURE__ */ new Set([this]) : da.add(this));
      var r = a.stack;
      this.componentDidCatch(a.value, {
        componentStack: r !== null ? r : ""
      });
    });
  }
  function fv(t, e, l, a, n) {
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
            return ge === null ? rs() : l.alternate === null && Zt === 0 && (Zt = 3), l.flags &= -257, l.flags |= 65536, l.lanes = n, a === Au ? l.flags |= 16384 : (e = l.updateQueue, e === null ? l.updateQueue = /* @__PURE__ */ new Set([a]) : e.add(a), Ro(t, a, n)), !1;
          case 22:
            return l.flags |= 65536, a === Au ? l.flags |= 16384 : (e = l.updateQueue, e === null ? (e = {
              transitions: null,
              markerInstances: null,
              retryQueue: /* @__PURE__ */ new Set([a])
            }, l.updateQueue = e) : (l = e.retryQueue, l === null ? e.retryQueue = /* @__PURE__ */ new Set([a]) : l.add(a)), Ro(t, a, n)), !1;
        }
        throw Error(u(435, l.tag));
      }
      return Ro(t, a, n), rs(), !1;
    }
    if (yt)
      return e = re.current, e !== null ? ((e.flags & 65536) === 0 && (e.flags |= 256), e.flags |= 65536, e.lanes = n, a !== mc && (t = Error(u(422), { cause: a }), di(Ze(t, l)))) : (a !== mc && (e = Error(u(423), {
        cause: a
      }), di(
        Ze(e, l)
      )), t = t.current.alternate, t.flags |= 65536, n &= -n, t.lanes |= n, a = Ze(a, l), n = kc(
        t.stateNode,
        a,
        n
      ), Tc(t, n), Zt !== 4 && (Zt = 2)), !1;
    var i = Error(u(520), { cause: a });
    if (i = Ze(i, l), Ci === null ? Ci = [i] : Ci.push(i), Zt !== 4 && (Zt = 2), e === null) return !0;
    a = Ze(a, l), l = e;
    do {
      switch (l.tag) {
        case 3:
          return l.flags |= 65536, t = n & -n, l.lanes |= t, t = kc(l.stateNode, a, t), Tc(l, t), !1;
        case 1:
          if (e = l.type, i = l.stateNode, (l.flags & 128) === 0 && (typeof e.getDerivedStateFromError == "function" || i !== null && typeof i.componentDidCatch == "function" && (da === null || !da.has(i))))
            return l.flags |= 65536, n &= -n, l.lanes |= n, n = Kd(n), Jd(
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
  var Ic = Error(u(461)), Wt = !1;
  function te(t, e, l, a) {
    e.child = t === null ? Ff(e, null, l, a) : Ga(
      e,
      t.child,
      l,
      a
    );
  }
  function kd(t, e, l, a, n) {
    l = l.render;
    var i = e.ref;
    if ("ref" in a) {
      var s = {};
      for (var r in a)
        r !== "ref" && (s[r] = a[r]);
    } else s = a;
    return Ha(e), a = Cc(
      t,
      e,
      l,
      s,
      i,
      n
    ), r = Dc(), t !== null && !Wt ? (Rc(t, e, n), Ll(t, e, n)) : (yt && r && Eu(e), e.flags |= 1, te(t, e, a, n), e.child);
  }
  function Id(t, e, l, a, n) {
    if (t === null) {
      var i = l.type;
      return typeof i == "function" && !rc(i) && i.defaultProps === void 0 && l.compare === null ? (e.tag = 15, e.type = i, Wd(
        t,
        e,
        i,
        a,
        n
      )) : (t = bu(
        l.type,
        null,
        a,
        e,
        e.mode,
        n
      ), t.ref = e.ref, t.return = e, e.child = t);
    }
    if (i = t.child, !ao(t, n)) {
      var s = i.memoizedProps;
      if (l = l.compare, l = l !== null ? l : oi, l(s, a) && t.ref === e.ref)
        return Ll(t, e, n);
    }
    return e.flags |= 1, t = Rl(i, a), t.ref = e.ref, t.return = e, e.child = t;
  }
  function Wd(t, e, l, a, n) {
    if (t !== null) {
      var i = t.memoizedProps;
      if (oi(i, a) && t.ref === e.ref)
        if (Wt = !1, e.pendingProps = a = i, ao(t, n))
          (t.flags & 131072) !== 0 && (Wt = !0);
        else
          return e.lanes = t.lanes, Ll(t, e, n);
    }
    return Wc(
      t,
      e,
      l,
      a,
      n
    );
  }
  function Fd(t, e, l, a) {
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
        return $d(
          t,
          e,
          i,
          l,
          a
        );
      }
      if ((l & 536870912) !== 0)
        e.memoizedState = { baseLanes: 0, cachePool: null }, t !== null && Nu(
          e,
          i !== null ? i.cachePool : null
        ), i !== null ? td(e, i) : Oc(), ed(e);
      else
        return a = e.lanes = 536870912, $d(
          t,
          e,
          i !== null ? i.baseLanes | l : l,
          l,
          a
        );
    } else
      i !== null ? (Nu(e, i.cachePool), td(e, i), sa(), e.memoizedState = null) : (t !== null && Nu(e, null), Oc(), sa());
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
  function $d(t, e, l, a, n) {
    var i = bc();
    return i = i === null ? null : { parent: kt._currentValue, pool: i }, e.memoizedState = {
      baseLanes: l,
      cachePool: i
    }, t !== null && Nu(e, null), Oc(), ed(e), t !== null && Ua(t, e, a, !0), e.childLanes = n, null;
  }
  function Xu(t, e) {
    return e = Zu(
      { mode: e.mode, children: e.children },
      t.mode
    ), e.ref = t.ref, t.child = e, e.return = t, e;
  }
  function Pd(t, e, l) {
    return Ga(e, t.child, null, l), t = Xu(e, e.pendingProps), t.flags |= 2, Re(e), e.memoizedState = null, t;
  }
  function dv(t, e, l) {
    var a = e.pendingProps, n = (e.flags & 128) !== 0;
    if (e.flags &= -129, t === null) {
      if (yt) {
        if (a.mode === "hidden")
          return t = Xu(e, a), e.lanes = 536870912, t.memoizedState = { baseLanes: 0, cachePool: null }, Ti(null, t);
        if (jc(e), (t = Bt) ? (t = zm(
          t,
          ke
        ), t = t !== null && t.data === "&" ? t : null, t !== null && (e.memoizedState = {
          dehydrated: t,
          treeContext: Fl !== null ? { id: hl, overflow: ml } : null,
          retryLane: 536870912,
          hydrationErrors: null
        }, l = wf(t), l.return = e, e.child = l, ae = e, Bt = null)) : t = null, t === null) throw Pl(e);
        return e.lanes = 536870912, null;
      }
      return Xu(e, a);
    }
    var i = t.memoizedState;
    if (i !== null) {
      var s = i.dehydrated;
      if (jc(e), n)
        if (e.flags & 256)
          e.flags &= -257, e = Pd(
            t,
            e,
            l
          );
        else if (e.memoizedState !== null)
          e.child = t.child, e.flags |= 128, e = null;
        else throw Error(u(558));
      else if (Wt || Ua(t, e, l, !1), n = (l & t.childLanes) !== 0, Wt || n) {
        if (ia.current === null) {
          if (a = qt, a !== null && (s = Br(a, l), s !== 0 && s !== i.retryLane))
            throw i.retryLane = s, Ma(t, s), je(a, t, s), Ic;
          rs();
        }
        e = Pd(
          t,
          e,
          l
        );
      } else
        t = i.treeContext, Bt = We(s.nextSibling), ae = e, yt = !0, $l = null, ke = !1, t !== null && Lf(e, t), e = Xu(e, a), e.flags |= 134221824;
      return e;
    }
    return t = Rl(t.child, {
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
  function Wc(t, e, l, a, n) {
    return Ha(e), l = Cc(
      t,
      e,
      l,
      a,
      void 0,
      n
    ), a = Dc(), t !== null && !Wt ? (Rc(t, e, n), Ll(t, e, n)) : (yt && a && Eu(e), e.flags |= 1, te(t, e, l, n), e.child);
  }
  function th(t, e, l, a, n, i) {
    return Ha(e), e.updateQueue = null, l = ad(
      e,
      a,
      l,
      n
    ), ld(t), a = Dc(), t !== null && !Wt ? (Rc(t, e, i), Ll(t, e, i)) : (yt && a && Eu(e), e.flags |= 1, te(t, e, l, i), e.child);
  }
  function eh(t, e, l, a, n) {
    if (Ha(e), e.stateNode === null) {
      var i = dn, s = l.contextType;
      typeof s == "object" && s !== null && (i = oe(s)), i = new l(a, i), e.memoizedState = i.state !== null && i.state !== void 0 ? i.state : null, i.updater = Jc, e.stateNode = i, i._reactInternals = e, i = e.stateNode, i.props = a, i.state = e.memoizedState, i.refs = {}, Ec(e), s = l.contextType, i.context = typeof s == "object" && s !== null ? oe(s) : dn, i.state = e.memoizedState, s = l.getDerivedStateFromProps, typeof s == "function" && (Kc(
        e,
        l,
        s,
        a
      ), i.state = e.memoizedState), typeof l.getDerivedStateFromProps == "function" || typeof i.getSnapshotBeforeUpdate == "function" || typeof i.UNSAFE_componentWillMount != "function" && typeof i.componentWillMount != "function" || (s = i.state, typeof i.componentWillMount == "function" && i.componentWillMount(), typeof i.UNSAFE_componentWillMount == "function" && i.UNSAFE_componentWillMount(), s !== i.state && Jc.enqueueReplaceState(i, i.state, null), Si(e, a, i, n), pi(), i.state = e.memoizedState), typeof i.componentDidMount == "function" && (e.flags |= 4194308), a = !0;
    } else if (t === null) {
      i = e.stateNode;
      var r = e.memoizedProps, g = Va(l, r);
      i.props = g;
      var T = i.context, A = l.contextType;
      s = dn, typeof A == "object" && A !== null && (s = oe(A));
      var w = l.getDerivedStateFromProps;
      A = typeof w == "function" || typeof i.getSnapshotBeforeUpdate == "function", r = e.pendingProps !== r, A || typeof i.UNSAFE_componentWillReceiveProps != "function" && typeof i.componentWillReceiveProps != "function" || (r || T !== s) && Yd(
        e,
        i,
        a,
        s
      ), la = !1;
      var E = e.memoizedState;
      i.state = E, Si(e, a, i, n), pi(), T = e.memoizedState, r || E !== T || la ? (typeof w == "function" && (Kc(
        e,
        l,
        w,
        a
      ), T = e.memoizedState), (g = la || Gd(
        e,
        l,
        g,
        a,
        E,
        T,
        s
      )) ? (A || typeof i.UNSAFE_componentWillMount != "function" && typeof i.componentWillMount != "function" || (typeof i.componentWillMount == "function" && i.componentWillMount(), typeof i.UNSAFE_componentWillMount == "function" && i.UNSAFE_componentWillMount()), typeof i.componentDidMount == "function" && (e.flags |= 4194308)) : (typeof i.componentDidMount == "function" && (e.flags |= 4194308), e.memoizedProps = a, e.memoizedState = T), i.props = a, i.state = T, i.context = s, a = g) : (typeof i.componentDidMount == "function" && (e.flags |= 4194308), a = !1);
    } else {
      i = e.stateNode, xc(t, e), s = e.memoizedProps, A = Va(l, s), i.props = A, w = e.pendingProps, E = i.context, T = l.contextType, g = dn, typeof T == "object" && T !== null && (g = oe(T)), r = l.getDerivedStateFromProps, (T = typeof r == "function" || typeof i.getSnapshotBeforeUpdate == "function") || typeof i.UNSAFE_componentWillReceiveProps != "function" && typeof i.componentWillReceiveProps != "function" || (s !== w || E !== g) && Yd(
        e,
        i,
        a,
        g
      ), la = !1, E = e.memoizedState, i.state = E, Si(e, a, i, n), pi();
      var j = e.memoizedState;
      s !== w || E !== j || la || t !== null && t.dependencies !== null && zu(t.dependencies) ? (typeof r == "function" && (Kc(
        e,
        l,
        r,
        a
      ), j = e.memoizedState), (A = la || Gd(
        e,
        l,
        A,
        a,
        E,
        j,
        g
      ) || t !== null && t.dependencies !== null && zu(t.dependencies)) ? (T || typeof i.UNSAFE_componentWillUpdate != "function" && typeof i.componentWillUpdate != "function" || (typeof i.componentWillUpdate == "function" && i.componentWillUpdate(a, j, g), typeof i.UNSAFE_componentWillUpdate == "function" && i.UNSAFE_componentWillUpdate(
        a,
        j,
        g
      )), typeof i.componentDidUpdate == "function" && (e.flags |= 4), typeof i.getSnapshotBeforeUpdate == "function" && (e.flags |= 1024)) : (typeof i.componentDidUpdate != "function" || s === t.memoizedProps && E === t.memoizedState || (e.flags |= 4), typeof i.getSnapshotBeforeUpdate != "function" || s === t.memoizedProps && E === t.memoizedState || (e.flags |= 1024), e.memoizedProps = a, e.memoizedState = j), i.props = a, i.state = j, i.context = g, a = A) : (typeof i.componentDidUpdate != "function" || s === t.memoizedProps && E === t.memoizedState || (e.flags |= 4), typeof i.getSnapshotBeforeUpdate != "function" || s === t.memoizedProps && E === t.memoizedState || (e.flags |= 1024), a = !1);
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
    )) : te(t, e, l, n), e.memoizedState = i.state, t = e.child) : t = Ll(
      t,
      e,
      n
    ), t;
  }
  function lh(t, e, l, a) {
    return Da(), e.flags |= 256, te(t, e, l, a), e.child;
  }
  var Fc = {
    dehydrated: null,
    treeContext: null,
    retryLane: 0,
    hydrationErrors: null
  };
  function $c(t) {
    return { baseLanes: t, cachePool: Zf() };
  }
  function Pc(t, e, l) {
    return t = t !== null ? t.childLanes & ~l : 0, e && (t |= we), t;
  }
  function ah(t, e, l) {
    var a = e.pendingProps, n = !1, i = (e.flags & 128) !== 0, s;
    if ((s = i) || (s = t !== null && t.memoizedState === null ? !1 : (fe.current & 2) !== 0), s && (n = !0, e.flags &= -129), s = (e.flags & 32) !== 0, e.flags &= -33, t === null) {
      if (yt) {
        if (n ? ua(e) : sa(), (t = Bt) ? (t = zm(
          t,
          ke
        ), t = t !== null && t.data !== "&" ? t : null, t !== null && (e.memoizedState = {
          dehydrated: t,
          treeContext: Fl !== null ? { id: hl, overflow: ml } : null,
          retryLane: 536870912,
          hydrationErrors: null
        }, l = wf(t), l.return = e, e.child = l, ae = e, Bt = null)) : t = null, t === null) throw Pl(e);
        return Po(t) ? e.lanes = 32 : e.lanes = 536870912, null;
      }
      return i = a.children, a = a.fallback, n ? (sa(), n = e.mode, i = Zu(
        { mode: "hidden", children: i },
        n
      ), a = Ca(
        a,
        n,
        l,
        null
      ), i.return = e, a.return = e, i.sibling = a, e.child = i, a = e.child, a.memoizedState = $c(l), a.childLanes = Pc(
        t,
        s,
        l
      ), e.memoizedState = Fc, Ti(null, a)) : (ua(e), to(e, i));
    }
    var r = t.memoizedState;
    if (r !== null) {
      var g = r.dehydrated;
      if (g !== null)
        return hv(
          t,
          e,
          i,
          s,
          a,
          g,
          r,
          l
        );
    }
    return n ? (sa(), n = a.fallback, i = e.mode, r = t.child, g = r.sibling, a = Rl(r, {
      mode: "hidden",
      children: a.children
    }), a.subtreeFlags = r.subtreeFlags & 1206910976, g !== null ? n = Rl(g, n) : (n = Ca(
      n,
      i,
      l,
      null
    ), n.flags |= 2), n.return = e, a.return = e, a.sibling = n, e.child = a, Ti(null, a), a = e.child, n = t.child.memoizedState, n === null ? n = $c(l) : (i = n.cachePool, i !== null ? (r = kt._currentValue, i = i.parent !== r ? { parent: r, pool: r } : i) : i = Zf(), n = {
      baseLanes: n.baseLanes | l,
      cachePool: i
    }), a.memoizedState = n, a.childLanes = Pc(
      t,
      s,
      l
    ), e.memoizedState = Fc, Ti(t.child, a)) : (ua(e), l = t.child, t = l.sibling, l = Rl(l, {
      mode: "visible",
      children: a.children
    }), l.return = e, l.sibling = null, t !== null && (s = e.deletions, s === null ? (e.deletions = [t], e.flags |= 16) : s.push(t)), e.child = l, e.memoizedState = null, l);
  }
  function to(t, e) {
    return e = Zu(
      { mode: "visible", children: e },
      t.mode
    ), e.return = t, t.child = e;
  }
  function Zu(t, e) {
    return t = Te(22, t, null, e), t.lanes = 0, t;
  }
  function Ku(t, e, l) {
    return Ga(e, t.child, null, l), t = to(
      e,
      e.pendingProps.children
    ), t.flags |= 2, e.memoizedState = null, t;
  }
  function hv(t, e, l, a, n, i, s, r) {
    if (l)
      return e.flags & 256 ? (ua(e), e.flags &= -257, Ku(
        t,
        e,
        r
      )) : e.memoizedState !== null ? (sa(), e.child = t.child, e.flags |= 128, null) : (sa(), i = n.fallback, s = e.mode, n = Zu(
        { mode: "visible", children: n.children },
        s
      ), i = Ca(
        i,
        s,
        r,
        null
      ), i.flags |= 2, n.return = e, i.return = e, n.sibling = i, e.child = n, Ga(e, t.child, null, r), n = e.child, n.memoizedState = $c(r), n.childLanes = Pc(
        t,
        a,
        r
      ), e.memoizedState = Fc, Ti(null, n));
    if (ua(e), Po(i)) {
      if (a = i.nextSibling && i.nextSibling.dataset, a) var g = a.dgst;
      return a = g, a !== "" && (n = Error(u(419)), n.stack = "", n.digest = a, di({ value: n, source: null, stack: null })), Ku(
        t,
        e,
        r
      );
    }
    if (Wt || Ua(t, e, r, !1), a = (r & t.childLanes) !== 0, Wt || a) {
      if (ia.current !== null)
        return Ku(
          t,
          e,
          r
        );
      if (a = qt, a !== null && (n = Br(
        a,
        r
      ), n !== 0 && n !== s.retryLane))
        throw s.retryLane = n, Ma(t, n), je(a, t, n), Ic;
      return $o(i) || rs(), Ku(
        t,
        e,
        r
      );
    }
    return $o(i) ? (e.flags |= 192, e.child = t.child, null) : (t = s.treeContext, Bt = We(i.nextSibling), ae = e, yt = !0, $l = null, ke = !1, t !== null && Lf(e, t), e = to(
      e,
      n.children
    ), e.flags |= 134221824, e);
  }
  function nh(t, e, l) {
    t.lanes |= e;
    var a = t.alternate;
    a !== null && (a.lanes |= e), Tu(t.return, e, l);
  }
  function ih(t) {
    for (var e = null; t !== null; ) {
      var l = t.alternate;
      l !== null && Ru(l) === null && (e = t), t = t.sibling;
    }
    return e;
  }
  function Ju(t, e, l, a, n, i) {
    var s = t.memoizedState;
    s === null ? t.memoizedState = {
      isBackwards: e,
      rendering: null,
      renderingStartTime: 0,
      last: a,
      tail: l,
      tailMode: n,
      treeForkCount: i
    } : (s.isBackwards = e, s.rendering = null, s.renderingStartTime = 0, s.last = a, s.tail = l, s.tailMode = n, s.treeForkCount = i);
  }
  function eo(t) {
    var e = t.child;
    for (t.child = null; e !== null; ) {
      var l = e.sibling;
      e.sibling = t.child, t.child = e, e = l;
    }
  }
  function lo(t, e, l) {
    var a = e.pendingProps, n = a.revealOrder, i = a.tail;
    a = a.children;
    var s = fe.current;
    if (e.flags & 128)
      return bi(e, s), null;
    var r = (s & 2) !== 0;
    if (r ? (s = s & 1 | 2, e.flags |= 128) : s &= 1, bi(e, s), n === "backwards" && t !== null ? (eo(t), te(t, e, a, l), eo(t)) : te(t, e, a, l), a = yt ? fi : 0, !r && t !== null && (t.flags & 128) !== 0)
      t: for (t = e.child; t !== null; ) {
        if (t.tag === 13)
          t.memoizedState !== null && nh(t, l, e);
        else if (t.tag === 19)
          nh(t, l, e);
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
        l = ih(e.child), l === null ? (n = e.child, e.child = null) : (n = l.sibling, l.sibling = null, eo(e)), Ju(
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
          if (t = n.alternate, t !== null && Ru(t) === null) {
            e.child = n;
            break;
          }
          t = n.sibling, n.sibling = l, l = n, n = t;
        }
        Ju(
          e,
          !0,
          l,
          null,
          i,
          a
        );
        break;
      case "together":
        Ju(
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
        l = ih(e.child), l === null ? (n = e.child, e.child = null) : (n = l.sibling, l.sibling = null), Ju(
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
  function uh(t, e, l) {
    var a = e.pendingProps;
    return ta(e, e.type, a.value), te(t, e, a.children, l), e.child;
  }
  function Ll(t, e, l) {
    if (t !== null && (e.dependencies = t.dependencies), fa |= e.lanes, (l & e.childLanes) === 0)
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
      for (t = e.child, l = Rl(t, t.pendingProps), e.child = l, l.return = e; t.sibling !== null; )
        t = t.sibling, l = l.sibling = Rl(t, t.pendingProps), l.return = e;
      l.sibling = null;
    }
    return e.child;
  }
  function ao(t, e) {
    return (t.lanes & e) !== 0 ? !0 : (t = t.dependencies, !!(t !== null && zu(t)));
  }
  function mv(t, e, l) {
    switch (e.tag) {
      case 3:
        Zl(e, e.stateNode.containerInfo), ta(e, kt, t.memoizedState.cache), Da();
        break;
      case 27:
      case 5:
        ka(e);
        break;
      case 4:
        Zl(e, e.stateNode.containerInfo);
        break;
      case 10:
        ta(
          e,
          e.type,
          e.memoizedProps.value
        );
        break;
      case 31:
        if (e.memoizedState !== null)
          return e.flags |= 128, jc(e), null;
        break;
      case 13:
        var a = e.memoizedState;
        if (a !== null) {
          if (a.dehydrated !== null)
            return ua(e), e.flags |= 128, null;
          a = Ua(
            t,
            e,
            l,
            !1
          );
          var n = e.child.childLanes;
          return a || (l & n) !== 0 ? ah(t, e, l) : (ua(e), t = Ll(
            t,
            e,
            l
          ), t !== null ? t.sibling : null);
        }
        ua(e);
        break;
      case 19:
        if (e.flags & 128)
          return lo(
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
            return lo(
              t,
              e,
              l
            );
          e.flags |= 128;
        }
        if (n = e.memoizedState, n !== null && (n.rendering = null, n.tail = null, n.lastEffect = null), bi(e, fe.current), a) break;
        return null;
      case 22:
        return e.lanes = 0, Fd(
          t,
          e,
          l,
          e.pendingProps
        );
      case 24:
        ta(e, kt, t.memoizedState.cache);
    }
    return Ll(t, e, l);
  }
  function sh(t, e, l) {
    if (t !== null)
      if (t.memoizedProps !== e.pendingProps)
        Wt = !0;
      else {
        if (!ao(t, l) && (e.flags & 128) === 0)
          return Wt = !1, mv(
            t,
            e,
            l
          );
        Wt = (t.flags & 131072) !== 0;
      }
    else
      Wt = !1, yt && (e.flags & 1048576) !== 0 && Bf(e, fi, e.index);
    switch (e.lanes = 0, e.tag) {
      case 16:
        t: {
          var a = e.pendingProps;
          if (t = Ba(e.elementType), e.type = t, typeof t == "function")
            rc(t) ? (a = Va(t, a), e.tag = 1, e = eh(
              null,
              e,
              t,
              a,
              l
            )) : (e.tag = 0, e = Wc(
              null,
              e,
              t,
              a,
              l
            ));
          else {
            if (t != null) {
              var n = t.$$typeof;
              if (n === L) {
                e.tag = 11, e = kd(
                  null,
                  e,
                  t,
                  a,
                  l
                );
                break t;
              } else if (n === gt) {
                e.tag = 14, e = Id(
                  null,
                  e,
                  t,
                  a,
                  l
                );
                break t;
              } else if (n === et) {
                e.tag = 10, e.type = t, e = uh(
                  null,
                  e,
                  l
                );
                break t;
              }
            }
            throw e = Tt(t) || t, Error(u(306, e, ""));
          }
        }
        return e;
      case 0:
        return Wc(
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
        ), eh(
          t,
          e,
          a,
          n,
          l
        );
      case 3:
        t: {
          if (Zl(
            e,
            e.stateNode.containerInfo
          ), t === null) throw Error(u(387));
          a = e.pendingProps;
          var i = e.memoizedState;
          n = i.element, xc(t, e), Si(e, a, null, l);
          var s = e.memoizedState;
          if (a = s.cache, ta(e, kt, a), a !== i.cache && yc(
            e,
            [kt],
            l,
            !0
          ), pi(), a = s.element, i.isDehydrated)
            if (i = {
              element: a,
              isDehydrated: !1,
              cache: s.cache
            }, e.updateQueue.baseState = i, e.memoizedState = i, e.flags & 256) {
              e = lh(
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
              ), di(n), e = lh(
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
              for (Bt = We(t.firstChild), ae = e, yt = !0, $l = null, ke = !0, l = Ff(
                e,
                null,
                a,
                l
              ), e.child = l; l; )
                l.flags = l.flags & -3 | 134221824, l = l.sibling;
            }
          else {
            if (Da(), a === n) {
              e = Ll(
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
        return En(t, e), t === null ? (l = Dm(
          e.type,
          null,
          e.pendingProps,
          null
        )) ? e.memoizedState = l : yt || (e.stateNode = fm(
          e.type,
          e.pendingProps,
          Ye.current,
          e
        )) : e.memoizedState = Dm(
          e.type,
          t.memoizedProps,
          e.pendingProps,
          t.memoizedState
        ), null;
      case 27:
        return ka(e), t === null && yt && (a = e.stateNode = jm(
          e.type,
          e.pendingProps,
          Ye.current
        ), ae = e, ke = !0, n = Bt, ga(e.type) ? (tr = n, Bt = We(a.firstChild)) : Bt = n), te(
          t,
          e,
          e.pendingProps.children,
          l
        ), En(t, e), t === null && (e.flags |= 4194304), e.child;
      case 5:
        return t === null && yt && ((n = a = Bt) && (a = cy(
          a,
          e.type,
          e.pendingProps,
          ke
        ), a !== null ? (e.stateNode = a, ae = e, Bt = We(a.firstChild), ke = !1, n = !0) : n = !1), n || Pl(e)), ka(e), n = e.type, i = e.pendingProps, s = t !== null ? t.memoizedProps : null, a = i.children, Zo(n, i) ? a = null : s !== null && Zo(n, s) && (e.flags |= 32), e.memoizedState !== null && (n = Cc(
          t,
          e,
          av,
          null,
          null,
          l
        ), Gn._currentValue = n), En(t, e), te(t, e, a, l), e.child;
      case 6:
        return t === null && yt && ((t = l = Bt) && (l = oy(
          l,
          e.pendingProps,
          ke
        ), l !== null ? (e.stateNode = l, ae = e, Bt = null, t = !0) : t = !1), t || Pl(e)), null;
      case 13:
        return ah(t, e, l);
      case 4:
        return Zl(
          e,
          e.stateNode.containerInfo
        ), a = e.pendingProps, t === null ? e.child = Ga(
          e,
          null,
          a,
          l
        ) : te(t, e, a, l), e.child;
      case 11:
        return kd(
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
        return uh(t, e, l);
      case 9:
        return n = e.type._context, a = e.pendingProps.children, Ha(e), n = oe(n), a = a(n), e.flags |= 1, te(t, e, a, l), e.child;
      case 14:
        return Id(
          t,
          e,
          e.type,
          e.pendingProps,
          l
        );
      case 15:
        return Wd(
          t,
          e,
          e.type,
          e.pendingProps,
          l
        );
      case 19:
        return lo(t, e, l);
      case 31:
        return dv(t, e, l);
      case 22:
        return Fd(
          t,
          e,
          l,
          e.pendingProps
        );
      case 24:
        return Ha(e), a = oe(kt), t === null ? (n = bc(), n === null && (n = qt, i = pc(), n.pooledCache = i, i.refCount++, i !== null && (n.pooledCacheLanes |= l), n = i), e.memoizedState = { parent: a, cache: n }, Ec(e), ta(e, kt, n)) : ((t.lanes & l) !== 0 && (xc(t, e), Si(e, null, null, l), pi()), n = t.memoizedState, i = e.memoizedState, n.parent !== a ? (n = { parent: a, cache: a }, e.memoizedState = n, e.lanes === 0 && (e.memoizedState = e.updateQueue.baseState = n), ta(e, kt, a)) : (a = i.cache, ta(e, kt, a), a !== n.cache && yc(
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
        }), a = e.pendingProps, a.name != null && a.name !== "auto" ? e.flags |= t === null ? 18882560 : 18874368 : yt && Eu(e), t !== null && t.memoizedProps.name !== a.name ? e.flags |= 4194816 : En(t, e), te(t, e, a.children, l), e.child;
      case 29:
        throw e.pendingProps;
    }
    throw Error(u(156, e.tag));
  }
  function Gl(t) {
    t.flags |= 4;
  }
  function no(t, e, l, a, n) {
    var i;
    if ((i = (t.mode & 32) !== 0) && (i = l === null ? wm(e, a) : wm(e, a) && (a.src !== l.src || a.srcSet !== l.srcSet)), i) {
      if (t.flags |= 16777216, (n & 335544128) === n)
        if (t.stateNode.complete) t.flags |= 8192;
        else if (Vh()) t.flags |= 8192;
        else
          throw La = Au, _c;
    } else t.flags &= -16777217;
  }
  function ch(t, e) {
    if (e.type !== "stylesheet" || (e.state.loading & 4) !== 0)
      t.flags &= -16777217;
    else if (t.flags |= 16777216, !qm(e))
      if (Vh()) t.flags |= 8192;
      else
        throw La = Au, _c;
  }
  function ku(t, e) {
    e !== null && (t.flags |= 4), t.flags & 16384 && (e = t.tag !== 22 ? Ee() : 536870912, t.lanes |= e, Nn |= e);
  }
  function zi(t, e) {
    if (!yt)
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
  function Lt(t) {
    var e = t.alternate !== null && t.alternate.child === t.child, l = 0, a = 0;
    if (e)
      for (var n = t.child; n !== null; )
        l |= n.lanes | n.childLanes, a |= n.subtreeFlags & 1206910976, a |= n.flags & 1206910976, n.return = t, n = n.sibling;
    else
      for (n = t.child; n !== null; )
        l |= n.lanes | n.childLanes, a |= n.subtreeFlags, a |= n.flags, n.return = t, n = n.sibling;
    return t.subtreeFlags |= a, t.childLanes = l, e;
  }
  function gv(t, e, l) {
    var a = e.pendingProps;
    switch (hc(e), e.tag) {
      case 16:
      case 15:
      case 0:
      case 11:
      case 7:
      case 8:
      case 12:
      case 9:
      case 14:
        return Lt(e), null;
      case 1:
        return Lt(e), null;
      case 3:
        return l = e.stateNode, a = null, t !== null && (a = t.memoizedState.cache), e.memoizedState.cache !== a && (e.flags |= 2048), wl(kt), Kl(), l.pendingContext && (l.context = l.pendingContext, l.pendingContext = null), (t === null || t.child === null) && (gn(e) ? Gl(e) : t === null || t.memoizedState.isDehydrated && (e.flags & 256) === 0 || (e.flags |= 1024, gc())), Lt(e), null;
      case 26:
        var n = e.type, i = e.memoizedState;
        return t === null ? (Gl(e), i !== null ? (Lt(e), ch(e, i)) : (Lt(e), no(
          e,
          n,
          null,
          a,
          l
        ))) : i ? i !== t.memoizedState ? (Gl(e), Lt(e), ch(e, i)) : (Lt(e), e.flags &= -16777217) : (t = t.memoizedProps, t !== a && Gl(e), Lt(e), no(
          e,
          n,
          t,
          a,
          l
        )), null;
      case 27:
        if (Ia(e), l = Ye.current, n = e.type, t !== null && e.stateNode != null)
          t.memoizedProps !== a && Gl(e);
        else {
          if (!a) {
            if (e.stateNode === null)
              throw Error(u(166));
            return Lt(e), e.subtreeFlags &= -33554433, null;
          }
          t = ee.current, gn(e) ? Gf(e) : (t = jm(n, a, l), e.stateNode = t, Gl(e));
        }
        return Lt(e), e.subtreeFlags &= -33554433, null;
      case 5:
        if (Ia(e), n = e.type, t !== null && e.stateNode != null)
          t.memoizedProps !== a && Gl(e);
        else {
          if (!a) {
            if (e.stateNode === null)
              throw Error(u(166));
            return Lt(e), e.subtreeFlags &= -33554433, null;
          }
          if (i = ee.current, gn(e))
            Gf(e);
          else {
            var s = wi(
              Ye.current
            );
            switch (i) {
              case 1:
                i = s.createElementNS(
                  "http://www.w3.org/2000/svg",
                  n
                );
                break;
              case 2:
                i = s.createElementNS(
                  "http://www.w3.org/1998/Math/MathML",
                  n
                );
                break;
              default:
                switch (n) {
                  case "svg":
                    i = s.createElementNS(
                      "http://www.w3.org/2000/svg",
                      n
                    );
                    break;
                  case "math":
                    i = s.createElementNS(
                      "http://www.w3.org/1998/Math/MathML",
                      n
                    );
                    break;
                  case "script":
                    i = s.createElement("div"), i.innerHTML = "<script><\/script>", i = i.removeChild(
                      i.firstChild
                    );
                    break;
                  case "select":
                    i = typeof a.is == "string" ? s.createElement("select", {
                      is: a.is
                    }) : s.createElement("select"), a.multiple ? i.multiple = !0 : a.size && (i.size = a.size);
                    break;
                  default:
                    i = typeof a.is == "string" ? s.createElement(n, { is: a.is }) : s.createElement(n);
                }
            }
            i[ce] = e, i[xe] = a;
            t: for (s = e.child; s !== null; ) {
              if (s.tag === 5 || s.tag === 6)
                i.appendChild(s.stateNode);
              else if (s.tag !== 4 && s.tag !== 27 && s.child !== null) {
                s.child.return = s, s = s.child;
                continue;
              }
              if (s === e) break t;
              for (; s.sibling === null; ) {
                if (s.return === null || s.return === e)
                  break t;
                s = s.return;
              }
              s.sibling.return = s.return, s = s.sibling;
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
            a && Gl(e);
          }
        }
        return Lt(e), e.subtreeFlags &= -33554433, no(
          e,
          e.type,
          t === null ? null : t.memoizedProps,
          e.pendingProps,
          l
        ), null;
      case 6:
        if (t && e.stateNode != null)
          t.memoizedProps !== a && Gl(e);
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
            t[ce] = e, t = !!(t.nodeValue === l || a !== null && a.suppressHydrationWarning === !0 || sm(t.nodeValue, l)), t || Pl(e, !0);
          } else
            t = wi(t).createTextNode(
              a
            ), t[ce] = e, e.stateNode = t;
        }
        return Lt(e), null;
      case 31:
        if (l = e.memoizedState, t === null || t.memoizedState !== null) {
          if (a = gn(e), l !== null) {
            if (t === null) {
              if (!a) throw Error(u(318));
              if (t = e.memoizedState, t = t !== null ? t.dehydrated : null, !t) throw Error(u(557));
              t[ce] = e;
            } else
              Da(), (e.flags & 128) === 0 && (e.memoizedState = null), e.flags |= 4;
            Lt(e), t = !1;
          } else
            l = gc(), t !== null && t.memoizedState !== null && (t.memoizedState.hydrationErrors = l), t = !0;
          if (!t)
            return e.flags & 256 ? (Re(e), e) : (Re(e), null);
          if ((e.flags & 128) !== 0)
            throw Error(u(558));
        }
        return Lt(e), null;
      case 13:
        if (a = e.memoizedState, t === null || t.memoizedState !== null && t.memoizedState.dehydrated !== null) {
          if (n = gn(e), a !== null && a.dehydrated !== null) {
            if (t === null) {
              if (!n) throw Error(u(318));
              if (n = e.memoizedState, n = n !== null ? n.dehydrated : null, !n) throw Error(u(317));
              n[ce] = e;
            } else
              Da(), (e.flags & 128) === 0 && (e.memoizedState = null), e.flags |= 4;
            Lt(e), n = !1;
          } else
            n = gc(), t !== null && t.memoizedState !== null && (t.memoizedState.hydrationErrors = n), n = !0;
          if (!n)
            return e.flags & 256 ? (Re(e), e) : (Re(e), null);
        }
        return Re(e), (e.flags & 128) !== 0 ? (e.lanes = l, e) : (l = a !== null, t = t !== null && t.memoizedState !== null, l && (a = e.child, n = null, a.alternate !== null && a.alternate.memoizedState !== null && a.alternate.memoizedState.cachePool !== null && (n = a.alternate.memoizedState.cachePool.pool), i = null, a.memoizedState !== null && a.memoizedState.cachePool !== null && (i = a.memoizedState.cachePool.pool), i !== n && (a.flags |= 2048)), l !== t && l && (e.child.flags |= 8192), ku(e, e.updateQueue), Lt(e), null);
      case 4:
        return Kl(), t === null && Go(e.stateNode.containerInfo), e.flags |= 67108864, Lt(e), null;
      case 10:
        return wl(e.type), Lt(e), null;
      case 19:
        if (Ac(e), a = e.memoizedState, a === null) return Lt(e), null;
        if (n = (e.flags & 128) !== 0, i = a.rendering, i === null)
          if (n) zi(a, !1);
          else {
            if (Zt !== 0 || t !== null && (t.flags & 128) !== 0)
              for (t = e.child; t !== null; ) {
                if (i = Ru(t), i !== null) {
                  for (e.flags |= 128, zi(a, !1), t = i.updateQueue, e.updateQueue = t, ku(e, t), e.subtreeFlags = 0, t = l, l = e.child; l !== null; )
                    Hf(l, t), l = l.sibling;
                  return bi(
                    e,
                    fe.current & 1 | 2
                  ), yt && Ul(e, a.treeForkCount), e.child;
                }
                t = t.sibling;
              }
            a.tail !== null && ve() > us && (e.flags |= 128, n = !0, zi(a, !1), e.lanes = 4194304);
          }
        else {
          if (!n)
            if (t = Ru(i), t !== null) {
              if (e.flags |= 128, n = !0, t = t.updateQueue, e.updateQueue = t, ku(e, t), zi(a, !0), a.tail === null && a.tailMode !== "collapsed" && a.tailMode !== "visible" && !i.alternate && !yt)
                return Lt(e), null;
            } else
              2 * ve() - a.renderingStartTime > us && l !== 536870912 && (e.flags |= 128, n = !0, zi(a, !1), e.lanes = 4194304);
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
          return a.rendering = t, a.tail = t.sibling, a.renderingStartTime = ve(), t.sibling = null, i = fe.current, i = n ? i & 1 | 2 : i & 1, a.tailMode === "visible" || a.tailMode === "collapsed" || !l || yt ? bi(e, i) : (l = i, vt(re, e), vt(fe, l), ge === null && (ge = e)), yt && Ul(e, a.treeForkCount), t;
        }
        return Lt(e), null;
      case 22:
      case 23:
        return Re(e), Nc(), a = e.memoizedState !== null, t !== null ? t.memoizedState !== null !== a && (e.flags |= 8192) : a && (e.flags |= 8192), a ? (l & 536870912) !== 0 && (e.flags & 128) === 0 && (Lt(e), e.subtreeFlags & 6 && (e.flags |= 8192)) : Lt(e), l = e.updateQueue, l !== null && ku(e, l.retryQueue), l = null, t !== null && t.memoizedState !== null && t.memoizedState.cachePool !== null && (l = t.memoizedState.cachePool.pool), a = null, e.memoizedState !== null && e.memoizedState.cachePool !== null && (a = e.memoizedState.cachePool.pool), a !== l && (e.flags |= 2048), t !== null && $t(qa), null;
      case 24:
        return l = null, t !== null && (l = t.memoizedState.cache), e.memoizedState.cache !== l && (e.flags |= 2048), wl(kt), Lt(e), null;
      case 25:
        return null;
      case 30:
        return e.flags |= 33554432, Lt(e), null;
    }
    throw Error(u(156, e.tag));
  }
  function vv(t, e) {
    switch (hc(e), e.tag) {
      case 1:
        return t = e.flags, t & 65536 ? (e.flags = t & -65537 | 128, e) : null;
      case 3:
        return wl(kt), Kl(), t = e.flags, (t & 65536) !== 0 && (t & 128) === 0 ? (e.flags = t & -65537 | 128, e) : null;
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
        return Kl(), null;
      case 10:
        return wl(e.type), null;
      case 22:
      case 23:
        return Re(e), Nc(), t !== null && $t(qa), t = e.flags, t & 65536 ? (e.flags = t & -65537 | 128, e) : null;
      case 24:
        return wl(kt), null;
      case 25:
        return null;
      default:
        return null;
    }
  }
  function oh(t, e) {
    switch (hc(e), e.tag) {
      case 3:
        wl(kt), Kl();
        break;
      case 26:
      case 27:
      case 5:
        Ia(e);
        break;
      case 4:
        Kl();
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
        wl(e.type);
        break;
      case 22:
      case 23:
        Re(e), Nc(), t !== null && $t(qa);
        break;
      case 24:
        wl(kt);
    }
  }
  function Oi(t, e) {
    try {
      var l = e.updateQueue, a = l !== null ? l.lastEffect : null;
      if (a !== null) {
        var n = a.next;
        l = n;
        do {
          if ((l.tag & t) === t) {
            a = void 0;
            var i = l.create, s = l.inst;
            a = i(), s.destroy = a;
          }
          l = l.next;
        } while (l !== n);
      }
    } catch (r) {
      Dt(e, e.return, r);
    }
  }
  function ca(t, e, l) {
    try {
      var a = e.updateQueue, n = a !== null ? a.lastEffect : null;
      if (n !== null) {
        var i = n.next;
        a = i;
        do {
          if ((a.tag & t) === t) {
            var s = a.inst, r = s.destroy;
            if (r !== void 0) {
              s.destroy = void 0, n = e;
              var g = l, T = r;
              try {
                T();
              } catch (A) {
                Dt(
                  n,
                  g,
                  A
                );
              }
            }
          }
          a = a.next;
        } while (a !== i);
      }
    } catch (A) {
      Dt(e, e.return, A);
    }
  }
  function rh(t) {
    var e = t.updateQueue;
    if (e !== null) {
      var l = t.stateNode;
      try {
        Pf(e, l);
      } catch (a) {
        Dt(t, t.return, a);
      }
    }
  }
  function fh(t, e, l) {
    l.props = Va(
      t.type,
      t.memoizedProps
    ), l.state = t.memoizedState;
    try {
      l.componentWillUnmount();
    } catch (a) {
      Dt(t, e, a);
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
            var n = t.stateNode, i = Cl(t.memoizedProps, n);
            (n.ref === null || n.ref.name !== i) && (n.ref = pm(i)), a = n.ref;
            break;
          case 7:
            if (t.stateNode === null) {
              var s = new Be(t);
              p(
                t.child,
                !1,
                uy,
                s,
                void 0,
                void 0
              ), t.stateNode = s;
            }
            a = t.stateNode;
            break;
          default:
            a = t.stateNode;
        }
        typeof l == "function" ? t.refCleanup = l(a) : l.current = a;
      }
    } catch (r) {
      Dt(t, e, r);
    }
  }
  function de(t, e) {
    var l = t.ref, a = t.refCleanup;
    if (l !== null)
      if (typeof a == "function")
        try {
          a();
        } catch (n) {
          Dt(t, e, n);
        } finally {
          t.refCleanup = null, t = t.alternate, t != null && (t.refCleanup = null);
        }
      else if (typeof l == "function")
        try {
          l(null);
        } catch (n) {
          Dt(t, e, n);
        }
      else l.current = null;
  }
  function Iu(t, e) {
    if ((t.tag === 5 || t.tag === 27 || t.tag === 6) && t.alternate === null && e !== null)
      for (var l = 0; l < e.length; l++)
        Tm(
          t.stateNode,
          e[l]
        );
  }
  function dh(t) {
    for (var e = t.return; e !== null && (uo(e) && Tm(t.stateNode, e.stateNode), !io(e)); )
      e = e.return;
  }
  function Ni(t) {
    for (var e = t.return; e !== null && (uo(e) && sy(t.stateNode, e.stateNode), !io(e)); )
      e = e.return;
  }
  function io(t) {
    return t.tag === 5 || t.tag === 3 || t.tag === 27;
  }
  function uo(t) {
    return t && t.tag === 7 && t.stateNode !== null;
  }
  function so(t) {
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
      Dt(t, t.return, n);
    }
  }
  function co(t, e, l) {
    try {
      var a = t.stateNode;
      Vv(a, t.type, l, e), a[xe] = e;
    } catch (n) {
      Dt(t, t.return, n);
    }
  }
  function hh(t) {
    return t.tag === 5 || t.tag === 3 || t.tag === 26 || t.tag === 27 && ga(t.type) || t.tag === 4;
  }
  function oo(t) {
    t: for (; ; ) {
      for (; t.sibling === null; ) {
        if (t.return === null || hh(t.return)) return null;
        t = t.return;
      }
      for (t.sibling.return = t.return, t = t.sibling; t.tag !== 5 && t.tag !== 6 && t.tag !== 18; ) {
        if (t.tag === 27 && ga(t.type) || t.flags & 2 || t.child === null || t.tag === 4) continue t;
        t.child.return = t, t = t.child;
      }
      if (!(t.flags & 2)) return t.stateNode;
    }
  }
  function ro(t, e, l, a) {
    var n = t.tag;
    if (n === 5 || n === 6)
      n = t.stateNode, e ? (l.nodeType === 9 ? l.body : l.nodeName === "HTML" ? l.ownerDocument.body : l).insertBefore(n, e) : (e = l.nodeType === 9 ? l.body : l.nodeName === "HTML" ? l.ownerDocument.body : l, e.appendChild(n), l = l._reactRootContainer, l != null || e.onclick !== null || (e.onclick = dl)), Iu(t, a), jt = !0;
    else if (n !== 4 && (n === 27 && (Iu(t, a), a = null, ga(t.type) && (l = t.stateNode, e = null)), t = t.child, t !== null))
      for (ro(
        t,
        e,
        l,
        a
      ), t = t.sibling; t !== null; )
        ro(
          t,
          e,
          l,
          a
        ), t = t.sibling;
  }
  function Wu(t, e, l, a) {
    var n = t.tag;
    if (n === 5 || n === 6)
      n = t.stateNode, e ? l.insertBefore(n, e) : l.appendChild(n), Iu(t, a), jt = !0;
    else if (n !== 4 && (n === 27 && (Iu(t, a), a = null, ga(t.type) && (l = t.stateNode)), t = t.child, t !== null))
      for (Wu(
        t,
        e,
        l,
        a
      ), t = t.sibling; t !== null; )
        Wu(
          t,
          e,
          l,
          a
        ), t = t.sibling;
  }
  function mh(t) {
    var e = t.stateNode, l = t.memoizedProps;
    try {
      for (var a = t.type, n = e.attributes; n.length; )
        e.removeAttributeNode(n[0]);
      he(e, a, l), e[ce] = t, e[xe] = l;
    } catch (i) {
      Dt(t, t.return, i);
    }
  }
  var Fu = !1, Ue = null;
  function gh(t) {
    (t.tag === 30 || (t.subtreeFlags & 33554432) !== 0) && (Fu = !0);
  }
  var vl = null;
  function vh() {
    var t = vl;
    return vl = null, t;
  }
  var ze = 0;
  function xn(t, e, l, a, n) {
    return ze = 0, yh(
      t.child,
      e,
      l,
      a,
      n
    );
  }
  function yh(t, e, l, a, n) {
    for (var i = !1; t !== null; ) {
      if (t.tag === 5) {
        var s = t.stateNode;
        if (a !== null) {
          var r = ko(s);
          a.push(r), r.view && (i = !0);
        } else
          i || ko(s).view && (i = !0);
        Fu = !0, vm(
          s,
          ze === 0 ? e : e + "_" + ze,
          l
        ), ze++;
      } else (t.tag !== 22 || t.memoizedState === null) && (t.tag === 30 && n || yh(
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
      t.tag === 5 ? ym(t.stateNode, t.memoizedProps) : (t.tag !== 22 || t.memoizedState === null) && (t.tag === 30 && e || yl(
        t.child,
        e
      )), t = t.sibling;
  }
  function $u(t) {
    if ((t.subtreeFlags & 18874368) !== 0)
      for (t = t.child; t !== null; ) {
        if ((t.tag !== 22 || t.memoizedState === null) && ($u(t), t.tag === 30 && (t.flags & 18874368) !== 0 && t.stateNode.paired)) {
          var e = t.memoizedProps;
          if (e.name == null || e.name === "auto")
            throw Error(u(544));
          var l = e.name;
          e = Dl(e.default, e.share), e !== "none" && (xn(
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
  function fo(t, e) {
    if (t.tag === 30) {
      var l = t.stateNode, a = t.memoizedProps, n = Cl(a, l), i = Dl(
        a.default,
        l.paired ? a.share : a.enter
      );
      i !== "none" ? xn(t, n, i, null, !1) ? ($u(t), l.paired || e || Cn(t, a.onEnter)) : yl(t.child, !1) : $u(t);
    } else if ((t.subtreeFlags & 33554432) !== 0)
      for (t = t.child; t !== null; )
        fo(t, e), t = t.sibling;
    else $u(t);
  }
  function ho(t) {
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
                  var i = Dl(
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
            ho(t);
          }
          t = t.sibling;
        }
    }
  }
  function mo(t) {
    if (t.tag === 30) {
      var e = t.memoizedProps, l = Cl(e, t.stateNode), a = Ue !== null ? Ue.get(l) : void 0, n = Dl(
        e.default,
        a !== void 0 ? e.share : e.exit
      );
      n !== "none" && (xn(t, l, n, null, !1) ? a !== void 0 ? (n = t.stateNode, a.paired = n, n.paired = a, Ue.delete(l), Cn(t, e.onShare)) : Cn(t, e.onExit) : yl(t.child, !1)), Ue !== null && ho(t);
    } else if ((t.subtreeFlags & 33554432) !== 0)
      for (t = t.child; t !== null; )
        mo(t), t = t.sibling;
    else
      Ue !== null && ho(t);
  }
  function ph(t) {
    for (t = t.child; t !== null; ) {
      if (t.tag === 30) {
        var e = t.memoizedProps, l = Cl(e, t.stateNode);
        e = Dl(e.default, e.update), t.flags &= -5, e !== "none" && xn(
          t,
          l,
          e,
          t.memoizedState = [],
          !1
        );
      } else
        (t.subtreeFlags & 33554432) !== 0 && ph(t);
      t = t.sibling;
    }
  }
  function go(t) {
    if ((t.subtreeFlags & 18874368) !== 0)
      for (t = t.child; t !== null; ) {
        if (t.tag !== 22 || t.memoizedState === null) {
          if (t.tag === 30 && (t.flags & 18874368) !== 0) {
            var e = t.stateNode;
            e.paired !== null && (e.paired = null, yl(t.child, !1));
          }
          go(t);
        }
        t = t.sibling;
      }
  }
  function Pu(t) {
    if (t.tag === 30)
      t.stateNode.paired = null, yl(t.child, !1), go(t);
    else if ((t.subtreeFlags & 33554432) !== 0)
      for (t = t.child; t !== null; )
        Pu(t), t = t.sibling;
    else go(t);
  }
  function Sh(t) {
    for (t = t.child; t !== null; )
      t.tag === 30 ? yl(t.child, !1) : (t.subtreeFlags & 33554432) !== 0 && Sh(t), t = t.sibling;
  }
  function vo(t, e, l, a, n, i, s) {
    for (var r = !1; e !== null; ) {
      if (e.tag === 5) {
        var g = e.stateNode;
        if (i !== null && ze < i.length) {
          var T = i[ze], A = ko(g);
          (T.view || A.view) && (r = !0);
          var w;
          if (w = (t.flags & 4) === 0)
            if (A.clip) w = !0;
            else {
              w = T.rect;
              var E = A.rect;
              w = w.y !== E.y || w.x !== E.x || w.height !== E.height || w.width !== E.width;
            }
          w && (t.flags |= 4), A.abs ? A = !T.abs : (T = T.rect, A = A.rect, A = T.height !== A.height || T.width !== A.width), A && (t.flags |= 32);
        } else t.flags |= 32;
        (t.flags & 4) !== 0 && vm(
          g,
          ze === 0 ? l : l + "_" + ze,
          n
        ), r && (t.flags & 4) !== 0 || (vl === null && (vl = []), vl.push(
          g,
          ze === 0 ? a : a + "_" + ze,
          e.memoizedProps
        )), ze++;
      } else (e.tag !== 22 || e.memoizedState === null) && (e.tag === 30 && s ? t.flags |= e.flags & 32 : vo(
        t,
        e.child,
        l,
        a,
        n,
        i,
        s
      ) && (r = !0));
      e = e.sibling;
    }
    return r;
  }
  function bh(t, e) {
    for (t = t.child; t !== null; ) {
      if (t.tag === 30) {
        var l = t.memoizedProps, a = t.stateNode, n = Cl(l, a), i = Dl(l.default, l.update), s;
        s = t.memoizedState, t.memoizedState = null, a = t;
        var r = t.child;
        ze = 0, n = vo(
          a,
          r,
          n,
          n,
          i,
          s,
          !1
        ), (t.flags & 4) !== 0 && n && Cn(t, l.onUpdate);
      } else
        (t.subtreeFlags & 33554432) !== 0 && bh(t);
      t = t.sibling;
    }
  }
  var ne = !1, Mt = !1, pl = !1, yo = !1, _h = typeof WeakSet == "function" ? WeakSet : Set, ie = null, Sl = !1, ji = !1, ts = !1, po = !1;
  function yv(t, e, l) {
    if (t = t.containerInfo, Qo = Yn, t = zf(t), ac(t)) {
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
            var i = n.anchorOffset, s = n.focusNode;
            n = n.focusOffset;
            try {
              a.nodeType, s.nodeType;
            } catch {
              a = null;
              break t;
            }
            var r = 0, g = -1, T = -1, A = 0, w = 0, E = t, j = null;
            e: for (; ; ) {
              for (var K; E !== a || i !== 0 && E.nodeType !== 3 || (g = r + i), E !== s || n !== 0 && E.nodeType !== 3 || (T = r + n), E.nodeType === 3 && (r += E.nodeValue.length), (K = E.firstChild) !== null; )
                j = E, E = K;
              for (; ; ) {
                if (E === t) break e;
                if (j === a && ++A === i && (g = r), j === s && ++w === n && (T = r), (K = E.nextSibling) !== null) break;
                E = j, j = E.parentNode;
              }
              E = K;
            }
            a = g === -1 || T === -1 ? null : { start: g, end: T };
          } else a = null;
        }
      a = a || { start: 0, end: 0 };
    } else a = null;
    for (Xo = { focusedElem: t, selectionRange: a }, Yn = !1, l = (l & 335544064) === l, ie = e, e = l ? 9270 : 1024; ie !== null; ) {
      if (t = ie, l && (a = t.deletions, a !== null))
        for (i = 0; i < a.length; i++)
          l && mo(a[i]);
      if (t.alternate === null && (t.flags & 2) !== 0)
        l && gh(t), es(l);
      else {
        if (t.tag === 22) {
          if (a = t.alternate, t.memoizedState !== null) {
            a !== null && a.memoizedState === null && l && mo(a), es(l);
            continue;
          } else if (a !== null && a.memoizedState !== null) {
            l && gh(t), es(l);
            continue;
          }
        }
        a = t.child, (t.subtreeFlags & e) !== 0 && a !== null ? (a.return = t, ie = a) : (l && ph(t), es(l));
      }
    }
    Ue = null;
  }
  function es(t) {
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
              var s = Va(
                e.type,
                n
              );
              l = i.getSnapshotBeforeUpdate(
                s,
                a
              ), i.__reactInternalSnapshotBeforeUpdate = l;
            } catch (r) {
              Dt(e, e.return, r);
            }
          }
          break;
        case 3:
          if ((n & 1024) !== 0) {
            if (a = e.stateNode.containerInfo, l = a.nodeType, l === 9)
              Fo(a);
            else if (l === 1)
              switch (a.nodeName) {
                case "HEAD":
                case "HTML":
                case "BODY":
                  Fo(a);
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
          l && a !== null && (l = Cl(
            a.memoizedProps,
            a.stateNode
          ), n = e.memoizedProps, n = Dl(n.default, n.update), n !== "none" && xn(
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
  function Eh(t, e, l) {
    var a = l.flags;
    switch (l.tag) {
      case 0:
      case 11:
      case 15:
        bl(t, l), a & 4 && Oi(5, l);
        break;
      case 1:
        if (bl(t, l), a & 4)
          if (t = l.stateNode, e === null)
            try {
              t.componentDidMount();
            } catch (s) {
              Dt(l, l.return, s);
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
            } catch (s) {
              Dt(
                l,
                l.return,
                s
              );
            }
          }
        a & 64 && rh(l), a & 512 && gl(l, l.return);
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
            Pf(t, e);
          } catch (s) {
            Dt(l, l.return, s);
          }
        }
        break;
      case 27:
        e === null && a & 4 && mh(l);
      case 26:
      case 5:
        bl(t, l), e === null && a & 4 && so(l), a & 512 && gl(l, l.return);
        break;
      case 12:
        bl(t, l);
        break;
      case 31:
        bl(t, l), a & 4 && Oh(t, l);
        break;
      case 13:
        bl(t, l), a & 4 && Nh(t, l), a & 64 && (t = l.memoizedState, t !== null && (t = t.dehydrated, t !== null && (l = Av.bind(
          null,
          l
        ), ry(t, l))));
        break;
      case 22:
        if (a = l.memoizedState !== null || ne, !a) {
          var i = e !== null && e.memoizedState !== null || Mt;
          e = ne, n = Mt, ne = a, (Mt = i) && !n ? (a = 2, (l.subtreeFlags & 8772) !== 0 && (a |= 1), ul(
            t,
            l,
            a
          )) : bl(t, l), ne = e, Mt = n;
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
  function So(t, e) {
    for (t = t.child; t !== null; )
      xh(t, e), t = t.sibling;
  }
  function xh(t, e) {
    switch (t.tag) {
      case 5:
      case 26:
        try {
          var l = t.stateNode;
          if (e) {
            var a = l.style;
            typeof a.setProperty == "function" ? a.setProperty("display", "none", "important") : a.display = "none";
          } else {
            var n = t.stateNode, i = t.memoizedProps.style, s = i != null && i.hasOwnProperty("display") ? i.display : null;
            n.style.display = s == null || typeof s == "boolean" ? "" : ("" + s).trim();
          }
        } catch (g) {
          Dt(t, t.return, g);
        }
        bo(t, e);
        break;
      case 6:
        try {
          t.stateNode.nodeValue = e ? "" : t.memoizedProps, jt = !0;
        } catch (g) {
          Dt(t, t.return, g);
        }
        break;
      case 18:
        try {
          var r = t.stateNode;
          e ? gm(r, !0) : gm(t.stateNode, !1);
        } catch (g) {
          Dt(t, t.return, g);
        }
        break;
      case 22:
      case 23:
        t.memoizedState === null && So(t, e);
        break;
      default:
        So(t, e);
    }
  }
  function bo(t, e) {
    if (t.subtreeFlags & 67108864)
      for (t = t.child; t !== null; ) {
        t: {
          var l = t, a = e;
          switch (l.tag) {
            case 4:
              xh(l, a);
              break t;
            case 22:
              l.memoizedState === null && bo(l, a);
              break t;
            default:
              bo(l, a);
          }
        }
        t = t.sibling;
      }
  }
  function Th(t) {
    var e = t.alternate;
    e !== null && (t.alternate = null, Th(e)), t.child = null, t.deletions = null, t.sibling = null, t.tag === 5 && (e = t.stateNode, e !== null && uu(e)), t.stateNode = null, t.return = null, t.dependencies = null, t.memoizedProps = null, t.memoizedState = null, t.pendingProps = null, t.stateNode = null, t.updateQueue = null;
  }
  var Vt = null, Oe = !1;
  function nl(t, e, l) {
    for (l = l.child; l !== null; )
      zh(t, e, l), l = l.sibling;
  }
  function zh(t, e, l) {
    if (se && typeof se.onCommitFiberUnmount == "function")
      try {
        se.onCommitFiberUnmount(Ol, l);
      } catch {
      }
    switch (l.tag) {
      case 26:
        Mt || de(l, e), nl(
          t,
          e,
          l
        ), l.memoizedState ? l.memoizedState.count-- : l.stateNode && !Mt && (l = l.stateNode, l.parentNode.removeChild(l));
        break;
      case 27:
        Mt || de(l, e), Ni(l);
        var a = Vt, n = Oe;
        ga(l.type) && (Vt = l.stateNode, Oe = !1), nl(
          t,
          e,
          l
        ), Am(
          l.stateNode,
          l.type,
          l.memoizedProps
        ), Vt = a, Oe = n;
        break;
      case 5:
        Mt || de(l, e), Ni(l);
      case 6:
        if (l.tag === 6 && Ni(l), a = Vt, n = Oe, Vt = null, nl(
          t,
          e,
          l
        ), Vt = a, Oe = n, Vt !== null)
          if (Oe)
            try {
              (Vt.nodeType === 9 ? Vt.body : Vt.nodeName === "HTML" ? Vt.ownerDocument.body : Vt).removeChild(l.stateNode), jt = !0;
            } catch (i) {
              Dt(
                l,
                e,
                i
              );
            }
          else
            try {
              Vt.removeChild(l.stateNode), jt = !0;
            } catch (i) {
              Dt(
                l,
                e,
                i
              );
            }
        break;
      case 18:
        Vt !== null && (Oe ? (t = Vt, mm(
          t.nodeType === 9 ? t.body : t.nodeName === "HTML" ? t.ownerDocument.body : t,
          l.stateNode
        ), Vn(t)) : mm(Vt, l.stateNode));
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
        ca(2, l, e), Mt || ca(4, l, e), nl(
          t,
          e,
          l
        );
        break;
      case 1:
        Mt || (de(l, e), a = l.stateNode, typeof a.componentWillUnmount == "function" && fh(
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
        Mt = (a = Mt) || l.memoizedState !== null, nl(
          t,
          e,
          l
        ), Mt = a;
        break;
      case 30:
        de(l, e), nl(
          t,
          e,
          l
        );
        break;
      case 7:
        Mt || de(l, e), nl(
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
  function Oh(t, e) {
    if (e.memoizedState === null && (t = e.alternate, t !== null && (t = t.memoizedState, t !== null))) {
      t = t.dehydrated;
      try {
        Vn(t);
      } catch (l) {
        Dt(e, e.return, l);
      }
    }
  }
  function Nh(t, e) {
    if (e.memoizedState === null && (t = e.alternate, t !== null && (t = t.memoizedState, t !== null && (t = t.dehydrated, t !== null))))
      try {
        Vn(t);
      } catch (l) {
        Dt(e, e.return, l);
      }
  }
  function pv(t) {
    switch (t.tag) {
      case 31:
      case 13:
      case 19:
        var e = t.stateNode;
        return e === null && (e = t.stateNode = new _h()), e;
      case 22:
        return t = t.stateNode, e = t._retryCache, e === null && (e = t._retryCache = new _h()), e;
      default:
        throw Error(u(435, t.tag));
    }
  }
  function ls(t, e) {
    var l = pv(t);
    e.forEach(function(a) {
      if (!l.has(a)) {
        l.add(a);
        var n = Mv.bind(null, t, a);
        a.then(n, n);
      }
    });
  }
  function Se(t, e, l) {
    var a = e.deletions;
    if (a !== null)
      for (var n = 0; n < a.length; n++) {
        var i = a[n], s = t, r = e, g = r;
        t: for (; g !== null; ) {
          switch (g.tag) {
            case 27:
              if (ga(g.type)) {
                Vt = g.stateNode, Oe = !1;
                break t;
              }
              break;
            case 5:
              Vt = g.stateNode, Oe = !1;
              break t;
            case 3:
            case 4:
              Vt = g.stateNode.containerInfo, Oe = !0;
              break t;
          }
          g = g.return;
        }
        if (Vt === null) throw Error(u(160));
        zh(s, r, i), Vt = null, Oe = !1, s = i.alternate, s !== null && (s.return = null), i.return = null;
      }
    if (e.subtreeFlags & 13886)
      for (e = e.child; e !== null; )
        jh(e, t, l), e = e.sibling;
  }
  var il = null;
  function jh(t, e, l) {
    var a = t.alternate, n = t.flags;
    switch (t.tag) {
      case 0:
      case 11:
      case 14:
      case 15:
        if (n & 4 && (a = t.updateQueue, a = a !== null ? a.events : null, a !== null))
          for (var i = 0; i < a.length; i++) {
            var s = a[i];
            s.ref.impl = s.nextImpl;
          }
        Se(e, t, l), be(t), n & 4 && (ca(3, t, t.return), Oi(3, t), ca(5, t, t.return));
        break;
      case 1:
        Se(e, t, l), be(t), n & 512 && (Mt || a === null || de(a, a.return)), n & 64 && ne && (t = t.updateQueue, t !== null && (e = t.callbacks, e !== null && (l = t.shared.hiddenCallbacks, t.shared.hiddenCallbacks = l === null ? e : l.concat(e))));
        break;
      case 26:
        if (i = il, Se(e, t, l), be(t), n & 512 && (Mt || a === null || de(a, a.return)), n & 4)
          if (n = a !== null ? a.memoizedState : null, l = t.memoizedState, a === null)
            if (l === null)
              if (t.stateNode === null)
                if (ne)
                  t.stateNode = fm(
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
                        a = n.getElementsByTagName("title")[0], (!a || a[ti] || a[ce] || a.namespaceURI === "http://www.w3.org/2000/svg" || a.hasAttribute("itemprop")) && (a = n.createElement(e), n.head.insertBefore(
                          a,
                          n.querySelector("head > title")
                        )), he(a, e, l), a[ce] = t, le(a), e = a;
                        break t;
                      case "link":
                        if (i = Hm(
                          "link",
                          "href",
                          n
                        ).get(e + (l.href || ""))) {
                          for (s = 0; s < i.length; s++)
                            if (a = i[s], a.getAttribute("href") === (l.href == null || l.href === "" ? null : l.href) && a.getAttribute("rel") === (l.rel == null ? null : l.rel) && a.getAttribute("title") === (l.title == null ? null : l.title) && a.getAttribute("crossorigin") === (l.crossOrigin == null ? null : l.crossOrigin)) {
                              i.splice(s, 1);
                              break e;
                            }
                        }
                        a = n.createElement(e), he(a, e, l), n.head.appendChild(a);
                        break;
                      case "meta":
                        if (i = Hm(
                          "meta",
                          "content",
                          n
                        ).get(e + (l.content || ""))) {
                          for (s = 0; s < i.length; s++)
                            if (a = i[s], a.getAttribute("content") === (l.content == null ? null : "" + l.content) && a.getAttribute("name") === (l.name == null ? null : l.name) && a.getAttribute("property") === (l.property == null ? null : l.property) && a.getAttribute("http-equiv") === (l.httpEquiv == null ? null : l.httpEquiv) && a.getAttribute("charset") === (l.charSet == null ? null : l.charSet)) {
                              i.splice(s, 1);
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
                ne || nr(i, t.type, t.stateNode);
            else
              t.stateNode = Um(
                i,
                l,
                t.memoizedProps
              );
          else
            n !== l ? (n === null ? (e = a.stateNode, e === null || Mt || e.parentNode.removeChild(e)) : n.count--, l === null ? ne || nr(i, t.type, t.stateNode) : Um(i, l, t.memoizedProps)) : l === null && t.stateNode !== null && co(
              t,
              t.memoizedProps,
              a.memoizedProps
            );
        break;
      case 27:
        Se(e, t, l), be(t), n & 512 && (Mt || a === null || de(a, a.return)), a !== null && n & 4 && co(
          t,
          t.memoizedProps,
          a.memoizedProps
        );
        break;
      case 5:
        if (i = pl, pl = !1, Se(e, t, l), pl = i, be(t), n & 512 && (Mt || a === null || de(a, a.return)), t.flags & 32) {
          e = t.stateNode;
          try {
            nn(e, ""), jt = !0;
          } catch (A) {
            Dt(t, t.return, A);
          }
        }
        n & 4 && t.stateNode != null && (e = t.memoizedProps, co(
          t,
          e,
          a !== null ? a.memoizedProps : e
        )), n & 1024 && (yo = !0);
        break;
      case 6:
        if (Se(e, t, l), be(t), n & 4) {
          if (t.stateNode === null)
            throw Error(u(162));
          e = t.memoizedProps, l = t.stateNode;
          try {
            l.nodeValue = e, jt = !0;
          } catch (A) {
            Dt(t, t.return, A);
          }
        }
        break;
      case 3:
        if (jt = !1, ys = null, i = il, il = qi(e.containerInfo), Se(e, t, l), il = i, be(t), n & 4 && a !== null && a.memoizedState.isDehydrated)
          try {
            Vn(e.containerInfo);
          } catch (A) {
            Dt(t, t.return, A);
          }
        yo && (yo = !1, Ah(t)), jt = !1;
        break;
      case 4:
        n = pl, pl = ne, a = kr(), i = il, il = qi(
          t.stateNode.containerInfo
        ), Se(e, t, l), be(t), il = i, jt && ji && (ts = !0), jt = a, pl = n;
        break;
      case 12:
        Se(e, t, l), be(t);
        break;
      case 31:
        Se(e, t, l), be(t), n & 4 && (e = t.updateQueue, e !== null && (t.updateQueue = null, ls(t, e)));
        break;
      case 13:
        Se(e, t, l), be(t), t.child.flags & 8192 && t.memoizedState !== null != (a !== null && a.memoizedState !== null) && (is = ve()), n & 4 && (e = t.updateQueue, e !== null && (t.updateQueue = null, ls(t, e)));
        break;
      case 22:
        i = t.memoizedState !== null, s = a !== null && a.memoizedState !== null;
        var r = ne, g = Mt, T = pl;
        ne = r || i, pl = T || i, Mt = g || s, Se(e, t, l), Mt = g, pl = T, ne = r, be(t), n & 8192 && (e = t.stateNode, e._visibility = i ? e._visibility & -2 : e._visibility | 1, !i || a === null || s || ne || Mt || (e = s || Mt, l = ne, a = Mt, ne = i || ne, Mt = e, oa(t, 2), ne = l, Mt = a), !i && pl || So(t, i)), n & 4 && (e = t.updateQueue, e !== null && (l = e.retryQueue, l !== null && (e.retryQueue = null, ls(t, l))));
        break;
      case 19:
        Se(e, t, l), be(t), n & 4 && (e = t.updateQueue, e !== null && (t.updateQueue = null, ls(t, e)));
        break;
      case 30:
        n & 512 && (Mt || a === null || de(a, a.return)), n = kr(), i = ji, s = (l & 335544064) === l, r = t.memoizedProps, ji = s && Dl(
          r.default,
          r.update
        ) !== "none", Se(e, t, l), be(t), s && a !== null && jt && (t.flags |= 4), ji = i, jt = n;
        break;
      case 21:
        break;
      case 7:
        n & 512 && (Mt || a === null || de(a, a.return)), a && a.stateNode !== null && (a.stateNode._fragmentFiber = t);
      default:
        Se(e, t, l), be(t);
    }
  }
  function be(t) {
    var e = t.flags;
    if (e & 2) {
      try {
        for (var l, a = t.return; a !== null; ) {
          if (hh(a)) {
            l = a;
            break;
          }
          a = a.return;
        }
        a = null;
        for (var n = t.return; n !== null; ) {
          if (uo(n)) {
            var i = n.stateNode;
            a === null ? a = [i] : a.push(i);
          }
          if (io(n)) break;
          n = n.return;
        }
        var s = a;
        if (l == null) throw Error(u(160));
        switch (l.tag) {
          case 27:
            var r = l.stateNode, g = oo(t);
            Wu(
              t,
              g,
              r,
              s
            );
            break;
          case 5:
            var T = l.stateNode;
            l.flags & 32 && (nn(T, ""), l.flags &= -33);
            var A = oo(t);
            Wu(
              t,
              A,
              T,
              s
            );
            break;
          case 3:
          case 4:
            var w = l.stateNode.containerInfo, E = oo(t);
            ro(
              t,
              E,
              w,
              s
            );
            break;
          default:
            throw Error(u(161));
        }
      } catch (j) {
        Dt(t, t.return, j);
      }
      t.flags &= -3;
    }
    e & 4096 && (t.flags &= -4097);
  }
  function Ah(t) {
    if (t.subtreeFlags & 1024)
      for (t = t.child; t !== null; ) {
        var e = t;
        Ah(e), e.tag === 5 && e.flags & 1024 && (e = e.stateNode, Yn = !0, e.reset(), Yn = !1), t = t.sibling;
      }
  }
  function Tn(t, e) {
    if (e.subtreeFlags & 9270)
      for (e = e.child; e !== null; )
        Mh(e, t), e = e.sibling;
    else bh(e);
  }
  function Mh(t, e) {
    var l = t.alternate;
    if (l === null) fo(t, !1);
    else
      switch (t.tag) {
        case 3:
          if (po = Sl = !1, vh(), Tn(e, t), !Sl && !ts) {
            if (t = vl, t !== null)
              for (var a = 0; a < t.length; a += 3) {
                l = t[a];
                var n = t[a + 1];
                ym(l, t[a + 2]), l = l.ownerDocument.documentElement, l !== null && l.animate(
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
            )), po = !0;
          }
          vl = null;
          break;
        case 5:
          Tn(e, t);
          break;
        case 4:
          a = Sl, Sl = !1, Tn(e, t), Sl && (ts = !0), Sl = a;
          break;
        case 22:
          t.memoizedState === null && (l.memoizedState !== null ? fo(t, !1) : Tn(e, t));
          break;
        case 30:
          a = Sl, n = vh(), Sl = !1, Tn(e, t), Sl && (t.flags |= 4);
          var i = t.memoizedProps, s = t.stateNode;
          e = Cl(i, s), s = Cl(l.memoizedProps, s);
          var r = Dl(i.default, i.update);
          r === "none" ? e = !1 : (i = l.memoizedState, l.memoizedState = null, l = t.child, ze = 0, e = vo(
            t,
            l,
            e,
            s,
            r,
            i,
            !0
          ), ze !== (i === null ? 0 : i.length) && (t.flags |= 32)), (t.flags & 4) !== 0 && e ? (Cn(
            t,
            t.memoizedProps.onUpdate
          ), vl = n) : n !== null && (n.push.apply(n, vl), vl = n), Sl = (t.flags & 32) !== 0 ? !0 : a;
          break;
        default:
          Tn(e, t);
      }
  }
  function bl(t, e) {
    if (e.subtreeFlags & 8772)
      for (e = e.child; e !== null; )
        Eh(t, e.alternate, e), e = e.sibling;
  }
  function oa(t, e) {
    for (t = t.child; t !== null; ) {
      var l = t, a = e;
      switch (l.tag) {
        case 0:
        case 11:
        case 14:
        case 15:
          ca(4, l, l.return), oa(
            l,
            a
          );
          break;
        case 1:
          de(l, l.return);
          var n = l.stateNode;
          typeof n.componentWillUnmount == "function" && fh(
            l,
            l.return,
            n
          ), oa(
            l,
            a
          );
          break;
        case 27:
          (a & 2) !== 0 && Am(
            l.stateNode,
            l.type,
            l.memoizedProps
          );
        case 5:
          de(l, l.return), l.tag !== 5 && l.tag !== 27 || Ni(l), oa(
            l,
            a
          );
          break;
        case 6:
          Ni(l);
          break;
        case 26:
          de(l, l.return), n = l.stateNode, l.memoizedState !== null || n === null || Mt || n.parentNode.removeChild(n), oa(
            l,
            a
          );
          break;
        case 22:
          l.memoizedState === null && oa(
            l,
            a
          );
          break;
        case 30:
          de(l, l.return), oa(
            l,
            a
          );
          break;
        case 7:
          de(l, l.return);
        default:
          oa(
            l,
            a
          );
      }
      t = t.sibling;
    }
  }
  function ul(t, e, l) {
    for (l = (e.subtreeFlags & 8772) !== 0 ? l : l & -2, e = e.child; e !== null; ) {
      var a = e.alternate, n = t, i = e, s = i.flags, r = (l & 1) !== 0;
      switch (i.tag) {
        case 0:
        case 11:
        case 15:
          ul(
            n,
            i,
            l
          ), Oi(4, i);
          break;
        case 1:
          if (ul(
            n,
            i,
            l
          ), a = i, n = a.stateNode, typeof n.componentDidMount == "function")
            try {
              n.componentDidMount();
            } catch (A) {
              Dt(a, a.return, A);
            }
          if (a = i, n = a.updateQueue, n !== null) {
            var g = a.stateNode;
            try {
              var T = n.shared.hiddenCallbacks;
              if (T !== null)
                for (n.shared.hiddenCallbacks = null, n = 0; n < T.length; n++)
                  $f(T[n], g);
            } catch (A) {
              Dt(a, a.return, A);
            }
          }
          r && s & 64 && rh(i), gl(i, i.return);
          break;
        case 27:
          (l & 2) !== 0 && mh(i);
        case 5:
          i.tag !== 5 && i.tag !== 27 || dh(i), ul(
            n,
            i,
            l
          ), r && a === null && s & 4 && so(i), gl(i, i.return);
          break;
        case 6:
          dh(i);
          break;
        case 26:
          g = i.stateNode, i.memoizedState !== null || g === null || ne || nr(
            qi(g.ownerDocument),
            i.type,
            g
          ), ul(
            n,
            i,
            l
          ), r && a === null && s & 4 && so(i), gl(i, i.return);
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
          ), r && s & 4 && Oh(n, i);
          break;
        case 13:
          ul(
            n,
            i,
            l
          ), r && s & 4 && Nh(n, i);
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
  function _o(t, e) {
    var l = null;
    t !== null && t.memoizedState !== null && t.memoizedState.cachePool !== null && (l = t.memoizedState.cachePool.pool), t = null, e.memoizedState !== null && e.memoizedState.cachePool !== null && (t = e.memoizedState.cachePool.pool), t !== l && (t != null && t.refCount++, l != null && hi(l));
  }
  function Eo(t, e) {
    t = null, e.alternate !== null && (t = e.alternate.memoizedState.cache), e = e.memoizedState.cache, e !== t && (e.refCount++, t != null && hi(t));
  }
  function Ie(t, e, l, a) {
    var n = (l & 335544064) === l;
    if (e.subtreeFlags & (n ? 10262 : 10256))
      for (e = e.child; e !== null; )
        Ch(
          t,
          e,
          l,
          a
        ), e = e.sibling;
    else n && Sh(e);
  }
  function Ch(t, e, l, a) {
    var n = (l & 335544064) === l;
    n && e.alternate === null && e.return !== null && e.return.alternate !== null && Pu(e);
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
        ), i & 2048 && Oi(9, e);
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
        ), n && po && (t = t.containerInfo, t = t.nodeType === 9 ? t.body : t.nodeName === "HTML" ? t.ownerDocument.body : t, t.style.viewTransitionName === "root" && (t.style.viewTransitionName = ""), t = t.ownerDocument.documentElement, t !== null && t.style.viewTransitionName === "none" && (t.style.viewTransitionName = "")), i & 2048 && (i = null, e.alternate !== null && (i = e.alternate.memoizedState.cache), e = e.memoizedState.cache, e !== i && (e.refCount++, i != null && hi(i)));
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
            var s = e.memoizedProps, r = s.id, g = s.onPostCommit;
            typeof g == "function" && g(
              r,
              e.alternate === null ? "mount" : "update",
              i.passiveEffectDuration,
              -0
            );
          } catch (T) {
            Dt(e, e.return, T);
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
        s = e.stateNode, r = e.alternate, e.memoizedState !== null ? (n && r !== null && r.memoizedState === null && Pu(r), s._visibility & 2 ? Ie(
          t,
          e,
          l,
          a
        ) : Ai(
          t,
          e
        )) : (n && r !== null && r.memoizedState !== null && Pu(e), s._visibility & 2 ? Ie(
          t,
          e,
          l,
          a
        ) : (s._visibility |= 2, zn(
          t,
          e,
          l,
          a,
          (e.subtreeFlags & 10256) !== 0 || !1
        ))), i & 2048 && _o(r, e);
        break;
      case 24:
        Ie(
          t,
          e,
          l,
          a
        ), i & 2048 && Eo(e.alternate, e);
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
  function zn(t, e, l, a, n) {
    for (n = n && ((e.subtreeFlags & 10256) !== 0 || !1), e = e.child; e !== null; ) {
      var i = t, s = e, r = l, g = a, T = s.flags;
      switch (s.tag) {
        case 0:
        case 11:
        case 15:
          zn(
            i,
            s,
            r,
            g,
            n
          ), Oi(8, s);
          break;
        case 23:
          break;
        case 22:
          var A = s.stateNode;
          s.memoizedState !== null ? A._visibility & 2 ? zn(
            i,
            s,
            r,
            g,
            n
          ) : Ai(
            i,
            s
          ) : (A._visibility |= 2, zn(
            i,
            s,
            r,
            g,
            n
          )), n && T & 2048 && _o(
            s.alternate,
            s
          );
          break;
        case 24:
          zn(
            i,
            s,
            r,
            g,
            n
          ), n && T & 2048 && Eo(s.alternate, s);
          break;
        default:
          zn(
            i,
            s,
            r,
            g,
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
            Ai(l, a), n & 2048 && _o(
              a.alternate,
              a
            );
            break;
          case 24:
            Ai(l, a), n & 2048 && Eo(a.alternate, a);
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
        Dh(
          t,
          e,
          l
        ), t = t.sibling;
  }
  function Dh(t, e, l) {
    switch (t.tag) {
      case 26:
        Xa(
          t,
          e,
          l
        ), t.flags & Qa && (t.memoizedState !== null ? Ty(
          l,
          il,
          t.memoizedState,
          t.memoizedProps
        ) : (t = t.stateNode, (e & 335544128) === e && Lm(l, t)));
        break;
      case 5:
        Xa(
          t,
          e,
          l
        ), t.flags & Qa && (t = t.stateNode, (e & 335544128) === e && Lm(l, t));
        break;
      case 3:
      case 4:
        var a = il;
        il = qi(t.stateNode.containerInfo), Xa(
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
  function Rh(t) {
    var e = t.alternate;
    if (e !== null && (t = e.child, t !== null)) {
      e.child = null;
      do
        e = t.sibling, t.sibling = null, t = e;
      while (t !== null);
    }
  }
  function Mi(t) {
    var e = t.deletions;
    if ((t.flags & 16) !== 0) {
      if (e !== null)
        for (var l = 0; l < e.length; l++) {
          var a = e[l];
          ie = a, Hh(
            a,
            t
          );
        }
      Rh(t);
    }
    if (t.subtreeFlags & 10256)
      for (t = t.child; t !== null; )
        Uh(t), t = t.sibling;
  }
  function Uh(t) {
    switch (t.tag) {
      case 0:
      case 11:
      case 15:
        Mi(t), t.flags & 2048 && ca(9, t, t.return);
        break;
      case 3:
        Mi(t);
        break;
      case 12:
        Mi(t);
        break;
      case 22:
        var e = t.stateNode;
        t.memoizedState !== null && e._visibility & 2 && (t.return === null || t.return.tag !== 13) ? (e._visibility &= -3, as(t)) : Mi(t);
        break;
      default:
        Mi(t);
    }
  }
  function as(t) {
    var e = t.deletions;
    if ((t.flags & 16) !== 0) {
      if (e !== null)
        for (var l = 0; l < e.length; l++) {
          var a = e[l];
          ie = a, Hh(
            a,
            t
          );
        }
      Rh(t);
    }
    for (t = t.child; t !== null; ) {
      switch (e = t, e.tag) {
        case 0:
        case 11:
        case 15:
          ca(8, e, e.return), as(e);
          break;
        case 22:
          l = e.stateNode, l._visibility & 2 && (l._visibility &= -3, as(e));
          break;
        default:
          as(e);
      }
      t = t.sibling;
    }
  }
  function Hh(t, e) {
    for (; ie !== null; ) {
      var l = ie;
      switch (l.tag) {
        case 0:
        case 11:
        case 15:
          ca(8, l, e);
          break;
        case 23:
        case 22:
          if (l.memoizedState !== null && l.memoizedState.cachePool !== null) {
            var a = l.memoizedState.cachePool.pool;
            a != null && a.refCount++;
          }
          break;
        case 24:
          hi(l.memoizedState.cache);
      }
      if (a = l.child, a !== null) a.return = l, ie = a;
      else
        t: for (l = t; ie !== null; ) {
          a = ie;
          var n = a.sibling, i = a.return;
          if (Th(a), a === l) {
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
  var Sv = {
    getCacheForType: function(t) {
      var e = oe(kt), l = e.data.get(t);
      return l === void 0 && (l = t(), e.data.set(t, l)), l;
    },
    cacheSignal: function() {
      return oe(kt).controller.signal;
    }
  }, bv = typeof WeakMap == "function" ? WeakMap : Map, At = 0, qt = null, St = null, _t = 0, Ct = 0, He = null, ra = !1, On = !1, xo = !1, Yl = 0, Zt = 0, fa = 0, Za = 0, ns = 0, we = 0, Nn = 0, Ci = null, Ne = null, To = !1, is = 0, wh = 0, us = 1 / 0, ss = null, da = null, Qt = 0, sl = null, Ka = null, _l = 0, zo = 0, Oo = null, qh = null, jn = null, An = null, Mn = null, Di = 0, cs = null;
  function qe() {
    return (At & 2) !== 0 && _t !== 0 ? _t & -_t : P.T !== null ? wo() : Lr();
  }
  function Bh() {
    if (we === 0)
      if ((_t & 536870912) === 0 || yt) {
        var t = Ta;
        Ta <<= 1, (Ta & 3932160) === 0 && (Ta = 262144), we = t;
      } else we = 536870912;
    return t = re.current, t !== null && (t.flags |= 32), we;
  }
  function Cn(t, e) {
    if (e != null) {
      var l = t.stateNode, a = l.ref;
      a === null && (a = l.ref = pm(
        Cl(t.memoizedProps, l)
      )), An === null && (An = []), An.push(e.bind(null, a));
    }
  }
  function je(t, e, l) {
    (t === qt && (Ct === 2 || Ct === 9) || t.cancelPendingCommit !== null) && (Dn(t, 0), ha(
      t,
      _t,
      we,
      !1
    )), fl(t, l), ((At & 2) === 0 || t !== qt) && (t === qt && ((At & 2) === 0 && (Za |= l), Zt === 4 && ha(
      t,
      _t,
      we,
      !1
    )), El(t));
  }
  function Lh(t, e, l) {
    if ((At & 6) !== 0) throw Error(u(327));
    var a = !l && (e & 127) === 0 && (e & t.expiredLanes) === 0 || y(t, e), n = a ? xv(t, e) : jo(t, e, !0), i = a;
    do {
      if (n === 0) {
        On && !a && ha(t, e, 0, !1);
        break;
      } else {
        if (l = t.current.alternate, i && !_v(l)) {
          n = jo(t, e, !1), i = !1;
          continue;
        }
        if (n === 2) {
          if (i = e, t.errorRecoveryDisabledLanes & i)
            var s = 0;
          else
            s = t.pendingLanes & -536870913, s = s !== 0 ? s : s & 536870912 ? 536870912 : 0;
          if (s !== 0) {
            e = s;
            t: {
              var r = t;
              n = Ci;
              var g = r.current.memoizedState.isDehydrated;
              if (g && (Dn(r, s).flags |= 256), s = jo(
                r,
                s,
                !1
              ), s !== 2 && s !== 6) {
                if (xo && !g) {
                  r.errorRecoveryDisabledLanes |= i, Za |= i, n = 4;
                  break t;
                }
                i = Ne, Ne = n, i !== null && (Ne === null ? Ne = i : Ne.push.apply(
                  Ne,
                  i
                ));
              }
              n = s;
            }
            if (i = !1, n !== 2) continue;
          }
        }
        if (n === 1) {
          Dn(t, 0), ha(t, e, 0, !0);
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
              ha(
                a,
                e,
                we,
                !ra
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
          if ((e & 62914560) === e && (n = is + 300 - ve(), 10 < n)) {
            if (ha(
              a,
              e,
              we,
              !ra
            ), za(a, 0, !0) !== 0) break t;
            _l = e, a.timeoutHandle = Jo(
              Gh.bind(
                null,
                a,
                l,
                Ne,
                ss,
                To,
                e,
                we,
                Za,
                Nn,
                ra,
                i,
                "Throttled",
                -0,
                0
              ),
              n
            );
            break t;
          }
          Gh(
            a,
            l,
            Ne,
            ss,
            To,
            e,
            we,
            Za,
            Nn,
            ra,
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
  function Gh(t, e, l, a, n, i, s, r, g, T, A, w, E, j) {
    t.timeoutHandle = -1;
    var K = e.subtreeFlags, $ = (i & 335544064) === i;
    if (w = null, ($ || K & 8192 || (K & 16785408) === 16785408) && (w = {
      stylesheets: null,
      count: 0,
      imgCount: 0,
      imgBytes: 0,
      suspenseyImages: [],
      waitingForImages: !0,
      waitingForViewTransition: !1,
      unsuspend: dl
    }, Ue = null, Dh(
      e,
      i,
      w
    ), $ && (K = w, $ = t.containerInfo, $ = ($.nodeType === 9 ? $ : $.ownerDocument).__reactViewTransition, $ != null && (K.count++, K.waitingForViewTransition = !0, K = Gi.bind(K), $.finished.then(K, K))), K = (i & 62914560) === i ? is - ve() : (i & 4194048) === i ? wh - ve() : 0, K = zy(
      w,
      K
    ), K !== null)) {
      _l = i, t.cancelPendingCommit = K(
        kh.bind(
          null,
          t,
          e,
          i,
          l,
          a,
          n,
          s,
          r,
          g,
          T,
          A,
          w,
          null,
          E,
          j
        )
      ), ha(t, i, s, !T);
      return;
    }
    kh(
      t,
      e,
      i,
      l,
      a,
      n,
      s,
      r,
      g,
      T,
      A,
      w
    );
  }
  function _v(t) {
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
  function ha(t, e, l, a) {
    e = V(t, e), e &= ~ns, e &= ~Za, t.suspendedLanes |= e, t.pingedLanes &= ~e, a && (t.warmLanes |= e), a = t.expirationTimes;
    for (var n = e; 0 < n; ) {
      var i = 31 - Pt(n), s = 1 << i;
      a[i] = -1, n &= ~s;
    }
    l !== 0 && wr(t, l, e);
  }
  function os() {
    return (At & 6) === 0 ? (Ri(0), !1) : !0;
  }
  function No() {
    if (St !== null) {
      if (Ct === 0)
        var t = St.return;
      else
        t = St, Hl = Ra = null, Uc(t), pn = null, vi = 0, t = St;
      for (; t !== null; )
        oh(t.alternate, t), t = t.return;
      St = null;
    }
  }
  function Dn(t, e) {
    var l = t.timeoutHandle;
    return l !== -1 && (t.timeoutHandle = -1, Zv(l)), l = t.cancelPendingCommit, l !== null && (t.cancelPendingCommit = null, l()), _l = 0, No(), qt = t, St = l = Rl(t.current, null), _t = e, Ct = 0, He = null, ra = !1, On = y(t, e), xo = !1, Nn = we = ns = Za = fa = Zt = 0, Ne = Ci = null, To = !1, Yl = V(t, e), yu(), l;
  }
  function Yh(t, e) {
    ht = null, P.H = Vu, e === yn || e === ju ? (e = kf(), Ct = 3) : e === _c ? (e = kf(), Ct = 4) : Ct = e === Ic ? 8 : e !== null && typeof e == "object" && typeof e.then == "function" ? 6 : 1, He = e, St === null && (Zt = 1, Qu(
      t,
      Ze(e, t.current)
    ));
  }
  function Vh() {
    var t = re.current;
    return t === null ? !0 : (_t & 4194048) === _t ? ge === null : (_t & 62914560) === _t || (_t & 536870912) !== 0 ? t === ge : !1;
  }
  function Qh() {
    var t = P.H;
    return P.H = Vu, t === null ? Vu : t;
  }
  function Xh() {
    var t = P.A;
    return P.A = Sv, t;
  }
  function rs() {
    Zt = 4, ra || (_t & 4194048) !== _t && re.current !== null || (On = !0), (fa & 134217727) === 0 && (Za & 134217727) === 0 || qt === null || ha(
      qt,
      _t,
      we,
      !1
    );
  }
  function jo(t, e, l) {
    var a = At;
    At |= 2;
    var n = Qh(), i = Xh();
    (qt !== t || _t !== e) && (ss = null, Dn(t, e)), e = !1;
    var s = Zt;
    t: do
      try {
        if (Ct !== 0 && St !== null) {
          var r = St, g = He;
          switch (Ct) {
            case 8:
              No(), s = 6;
              break t;
            case 3:
            case 2:
            case 9:
            case 6:
              re.current === null && (e = !0);
              var T = Ct;
              if (Ct = 0, He = null, Rn(t, r, g, T), l && On) {
                s = 0;
                break t;
              }
              break;
            default:
              T = Ct, Ct = 0, He = null, Rn(t, r, g, T);
          }
        }
        Ev(), s = Zt;
        break;
      } catch (A) {
        Yh(t, A);
      }
    while (!0);
    return e && t.shellSuspendCounter++, Hl = Ra = null, At = a, P.H = n, P.A = i, St === null && (qt = null, _t = 0, yu()), s;
  }
  function Ev() {
    for (; St !== null; ) Zh(St);
  }
  function xv(t, e) {
    var l = At;
    At |= 2;
    var a = Qh(), n = Xh();
    qt !== t || _t !== e ? (ss = null, us = ve() + 500, Dn(t, e)) : On = y(
      t,
      e
    );
    t: do
      try {
        if (Ct !== 0 && St !== null) {
          e = St;
          var i = He;
          e: switch (Ct) {
            case 1:
              Ct = 0, He = null, Rn(t, e, i, 1);
              break;
            case 2:
            case 9:
              if (Kf(i)) {
                Ct = 0, He = null, Kh(e);
                break;
              }
              e = function() {
                Ct !== 2 && Ct !== 9 || qt !== t || (Ct = 7), El(t);
              }, i.then(e, e);
              break t;
            case 3:
              Ct = 7;
              break t;
            case 4:
              Ct = 5;
              break t;
            case 7:
              Kf(i) ? (Ct = 0, He = null, Kh(e)) : (Ct = 0, He = null, Rn(t, e, i, 7));
              break;
            case 5:
              var s = null;
              switch (St.tag) {
                case 26:
                  s = St.memoizedState;
                case 5:
                case 27:
                  var r = St;
                  if (s ? qm(s) : r.stateNode.complete) {
                    Ct = 0, He = null;
                    var g = r.sibling;
                    if (g !== null) St = g;
                    else {
                      var T = r.return;
                      T !== null ? (St = T, fs(T)) : St = null;
                    }
                    break e;
                  }
              }
              Ct = 0, He = null, Rn(t, e, i, 5);
              break;
            case 6:
              Ct = 0, He = null, Rn(t, e, i, 6);
              break;
            case 8:
              No(), Zt = 6;
              break t;
            default:
              throw Error(u(462));
          }
        }
        Tv();
        break;
      } catch (A) {
        Yh(t, A);
      }
    while (!0);
    return Hl = Ra = null, P.H = a, P.A = n, At = l, St !== null ? 0 : (qt = null, _t = 0, yu(), Zt);
  }
  function Tv() {
    for (; St !== null && !Pi(); )
      Zh(St);
  }
  function Zh(t) {
    var e = sh(t.alternate, t, Yl);
    t.memoizedProps = t.pendingProps, e === null ? fs(t) : St = e;
  }
  function Kh(t) {
    var e = t, l = e.alternate;
    switch (e.tag) {
      case 15:
      case 0:
        e = th(
          l,
          e,
          e.pendingProps,
          e.type,
          void 0,
          _t
        );
        break;
      case 11:
        e = th(
          l,
          e,
          e.pendingProps,
          e.type.render,
          e.ref,
          _t
        );
        break;
      case 5:
        Uc(e);
        var a = e;
        a === ae && (yt ? (xu(a), a.tag === 5 && a.stateNode != null && (Bt = a.stateNode)) : (xu(a), yt = !0));
      default:
        oh(l, e), e = St = Hf(e, Yl), e = sh(l, e, Yl);
    }
    t.memoizedProps = t.pendingProps, e === null ? fs(t) : St = e;
  }
  function Rn(t, e, l, a) {
    Hl = Ra = null, Uc(e), pn = null, vi = 0;
    var n = e.return;
    try {
      if (fv(
        t,
        n,
        e,
        l,
        _t
      )) {
        Zt = 1, Qu(
          t,
          Ze(l, t.current)
        ), St = null;
        return;
      }
    } catch (i) {
      if (n !== null) throw St = n, i;
      Zt = 1, Qu(
        t,
        Ze(l, t.current)
      ), St = null;
      return;
    }
    e.flags & 32768 ? (yt || a === 1 ? t = !0 : On || (_t & 536870912) !== 0 ? t = !1 : (ra = t = !0, (a === 2 || a === 9 || a === 3 || a === 6) && (a = re.current, a !== null && a.tag === 13 && (a.flags |= 16384))), Jh(e, t)) : fs(e);
  }
  function fs(t) {
    var e = t;
    do {
      if ((e.flags & 32768) !== 0) {
        Jh(
          e,
          ra
        );
        return;
      }
      t = e.return;
      var l = gv(
        e.alternate,
        e,
        Yl
      );
      if (l !== null) {
        St = l;
        return;
      }
      if (e = e.sibling, e !== null) {
        St = e;
        return;
      }
      St = e = t;
    } while (e !== null);
    Zt === 0 && (Zt = 5);
  }
  function Jh(t, e) {
    do {
      var l = vv(t.alternate, t);
      if (l !== null) {
        l.flags &= 32767, St = l;
        return;
      }
      if (l = t.return, l !== null && (l.flags |= 32768, l.subtreeFlags = 0, l.deletions = null), !e && (t = t.sibling, t !== null)) {
        St = t;
        return;
      }
      St = t = l;
    } while (t !== null);
    Zt = 6, St = null;
  }
  function kh(t, e, l, a, n, i, s, r, g, T, A, w) {
    t.cancelPendingCommit = null;
    do
      ds();
    while (Qt !== 0);
    if ((At & 6) !== 0) throw Error(u(327));
    if (e !== null) {
      if (e === t.current) throw Error(u(177));
      t === qt && (St = qt = null, _t = 0), Ka = e, sl = t, _l = l, Oo = n, qh = a, zv(
        t,
        e,
        l,
        s,
        r,
        g,
        w
      );
    }
  }
  function zv(t, e, l, a, n, i, s) {
    var r = e.lanes | e.childLanes;
    if (zo = r, r |= cc, qs(
      t,
      l,
      r,
      a,
      n,
      i
    ), An = null, (l & 335544064) === l ? (Mn = P0(t), a = 10262) : (Mn = null, a = 10256), (e.subtreeFlags & a) !== 0 || (e.flags & a) !== 0 ? (t.callbackNode = null, t.callbackPriority = 0, Cv(Ea, function() {
      return Do(), null;
    })) : (t.callbackNode = null, t.callbackPriority = 0), Fu = !1, a = (e.flags & 13878) !== 0, (e.subtreeFlags & 13878) !== 0 || a) {
      a = P.T, P.T = null, n = ot.p, ot.p = 2, i = At, At |= 4;
      try {
        yv(t, e, l);
      } finally {
        At = i, ot.p = n, P.T = a;
      }
    }
    Qt = 1, Fu ? jn = Fv(
      s,
      t.containerInfo,
      Mn,
      Ao,
      Mo,
      Nv,
      Co,
      Do,
      Ov
    ) : (Ao(), Mo(), Co());
  }
  function Ov(t) {
    if (Qt !== 0) {
      var e = sl.onRecoverableError;
      e(t, { componentStack: null });
    }
  }
  function Nv() {
    Qt === 3 && (Qt = 0, Mh(Ka, sl), Qt = 4);
  }
  function Ao() {
    if (Qt === 1) {
      Qt = 0;
      var t = sl, e = Ka, l = _l, a = (e.flags & 13878) !== 0;
      if ((e.subtreeFlags & 13878) !== 0 || a) {
        a = P.T, P.T = null;
        var n = ot.p;
        ot.p = 2;
        var i = At;
        At |= 4;
        try {
          ji = ts = !1, jh(e, t, l), l = Xo;
          var s = zf(t.containerInfo), r = l.focusedElem, g = l.selectionRange;
          if (s !== r && r && r.ownerDocument && Tf(
            r.ownerDocument.documentElement,
            r
          )) {
            if (g !== null && ac(r)) {
              var T = g.start, A = g.end;
              if (A === void 0 && (A = T), "selectionStart" in r)
                r.selectionStart = T, r.selectionEnd = Math.min(
                  A,
                  r.value.length
                );
              else {
                var w = r.ownerDocument || document, E = w && w.defaultView || window;
                if (E.getSelection) {
                  var j = E.getSelection(), K = r.textContent.length, $ = Math.min(g.start, K), mt = g.end === void 0 ? $ : Math.min(g.end, K);
                  !j.extend && $ > mt && (s = mt, mt = $, $ = s);
                  var x = xf(
                    r,
                    $
                  ), b = xf(
                    r,
                    mt
                  );
                  if (x && b && (j.rangeCount !== 1 || j.anchorNode !== x.node || j.anchorOffset !== x.offset || j.focusNode !== b.node || j.focusOffset !== b.offset)) {
                    var N = w.createRange();
                    N.setStart(x.node, x.offset), j.removeAllRanges(), $ > mt ? (j.addRange(N), j.extend(b.node, b.offset)) : (N.setEnd(b.node, b.offset), j.addRange(N));
                  }
                }
              }
            }
            for (w = [], j = r; j = j.parentNode; )
              j.nodeType === 1 && w.push({
                element: j,
                left: j.scrollLeft,
                top: j.scrollTop
              });
            for (typeof r.focus == "function" && r.focus(), r = 0; r < w.length; r++) {
              var H = w[r];
              H.element.scrollLeft = H.left, H.element.scrollTop = H.top;
            }
          }
          Yn = !!Qo, Xo = Qo = null;
        } finally {
          At = i, ot.p = n, P.T = a;
        }
      }
      t.current = e, Qt = 2;
    }
  }
  function Mo() {
    if (Qt === 2) {
      Qt = 0;
      var t = sl, e = Ka, l = (e.flags & 8772) !== 0;
      if ((e.subtreeFlags & 8772) !== 0 || l) {
        l = P.T, P.T = null;
        var a = ot.p;
        ot.p = 2;
        var n = At;
        At |= 4;
        try {
          Eh(t, e.alternate, e);
        } finally {
          At = n, ot.p = a, P.T = l;
        }
      }
      Qt = 3;
    }
  }
  function Co() {
    if (Qt === 4 || Qt === 3) {
      Qt = 0;
      var t = jn;
      jn = null, tu();
      var e = sl, l = Ka, a = _l, n = qh, i = (a & 335544064) === a ? 10262 : 10256;
      if ((l.subtreeFlags & i) !== 0 || (l.flags & i) !== 0 ? Qt = 5 : (Qt = 0, Ka = sl = null, Ih(e, e.pendingLanes)), i = e.pendingLanes, i === 0 && (da = null), Ls(a), l = l.stateNode, se && typeof se.onCommitFiberRoot == "function")
        try {
          se.onCommitFiberRoot(
            Ol,
            l,
            void 0,
            (l.current.flags & 128) === 128
          );
        } catch {
        }
      if (n !== null) {
        l = P.T, i = ot.p, ot.p = 2, P.T = null;
        try {
          for (var s = e.onRecoverableError, r = 0; r < n.length; r++) {
            var g = n[r];
            s(g.value, {
              componentStack: g.stack
            });
          }
        } finally {
          P.T = l, ot.p = i;
        }
      }
      if (n = An, s = Mn, Mn = null, n !== null && (An = null, s === null && (s = []), t !== null))
        for (g = 0; g < n.length; g++)
          l = (0, n[g])(
            s
          ), l !== void 0 && t.finished.finally(l);
      (_l & 3) !== 0 && ds(), El(e), i = e.pendingLanes, (a & 261930) !== 0 && (i & 42) !== 0 ? e === cs ? Di++ : (Di = 0, cs = e) : (Di = 0, cs = null), Ri(0);
    }
  }
  function Ih(t, e) {
    (t.pooledCacheLanes &= e) === 0 && (e = t.pooledCache, e != null && (t.pooledCache = null, hi(e)));
  }
  function ds() {
    return jn !== null && (jn.skipTransition(), jn = null), Ao(), Mo(), Co(), Do();
  }
  function Do() {
    if (Qt !== 5) return !1;
    var t = sl, e = zo;
    zo = 0;
    var l = Ls(_l), a = P.T, n = ot.p;
    try {
      ot.p = 32 > l ? 32 : l, P.T = null, l = Oo, Oo = null;
      var i = sl, s = _l;
      if (Qt = 0, Ka = sl = null, _l = 0, (At & 6) !== 0) throw Error(u(331));
      var r = At;
      if (At |= 4, Uh(i.current), Ch(
        i,
        i.current,
        s,
        l
      ), At = r, Ri(0, !1), se && typeof se.onPostCommitFiberRoot == "function")
        try {
          se.onPostCommitFiberRoot(Ol, i);
        } catch {
        }
      return !0;
    } finally {
      ot.p = n, P.T = a, Ih(t, e);
    }
  }
  function Wh(t, e, l) {
    e = Ze(l, e), e = kc(t.stateNode, e, 2), t = na(t, e, 2), t !== null && (fl(t, 2), El(t));
  }
  function Dt(t, e, l) {
    if (t.tag === 3)
      Wh(t, t, l);
    else
      for (; e !== null; ) {
        if (e.tag === 3) {
          Wh(
            e,
            t,
            l
          );
          break;
        } else if (e.tag === 1) {
          var a = e.stateNode;
          if (typeof e.type.getDerivedStateFromError == "function" || typeof a.componentDidCatch == "function" && (da === null || !da.has(a))) {
            t = Ze(l, t), l = Kd(2), a = na(e, l, 2), a !== null && (Jd(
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
  function Ro(t, e, l) {
    var a = t.pingCache;
    if (a === null) {
      a = t.pingCache = new bv();
      var n = /* @__PURE__ */ new Set();
      a.set(e, n);
    } else
      n = a.get(e), n === void 0 && (n = /* @__PURE__ */ new Set(), a.set(e, n));
    n.has(l) || (xo = !0, n.add(l), t = jv.bind(null, t, e, l), e.then(t, t));
  }
  function jv(t, e, l) {
    var a = t.pingCache;
    a !== null && a.delete(e), t.pingedLanes |= t.suspendedLanes & l, t.warmLanes &= ~l, qt === t && (_t & l) === l && ((Zt === 4 || Zt === 3 && (_t & 62914560) === _t && 300 > ve() - is) && (At & 2) === 0 ? Dn(t, 0) : ns |= l, Nn === _t && (Nn = 0)), El(t);
  }
  function Fh(t, e) {
    e === 0 && (e = Ee()), t = Ma(t, e), t !== null && (fl(t, e), El(t));
  }
  function Av(t) {
    var e = t.memoizedState, l = 0;
    e !== null && (l = e.retryLane), Fh(t, l);
  }
  function Mv(t, e) {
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
    a !== null && a.delete(e), Fh(t, l);
  }
  function Cv(t, e) {
    return Fa(t, e);
  }
  var Un = null, Hn = null, Uo = !1, hs = !1, Ho = !1, ma = 0;
  function El(t) {
    t !== Hn && t.next === null && (Hn === null ? Un = Hn = t : Hn = Hn.next = t), hs = !0, Uo || (Uo = !0, Rv());
  }
  function Ri(t, e) {
    if (!Ho && hs) {
      Ho = !0;
      do
        for (var l = !1, a = Un; a !== null; ) {
          if (t !== 0) {
            var n = a.pendingLanes;
            if (n === 0) var i = 0;
            else {
              var s = a.suspendedLanes, r = a.pingedLanes;
              i = (1 << 31 - Pt(42 | t) + 1) - 1, i &= n & ~(s & ~r), i = i & 201326741 ? i & 201326741 | 1 : i ? i | 2 : 0;
            }
            i !== 0 && (l = !0, em(a, i));
          } else
            i = _t, i = za(
              a,
              a === qt ? i : 0,
              a.cancelPendingCommit !== null || a.timeoutHandle !== -1
            ), (i & 3) === 0 || y(a, i) || (l = !0, em(a, i));
          a = a.next;
        }
      while (l);
      Ho = !1;
    }
  }
  function Dv() {
    $h();
  }
  function $h() {
    hs = Uo = !1;
    var t = 0;
    ma !== 0 && Xv() && (t = ma);
    for (var e = ve(), l = null, a = Un; a !== null; ) {
      var n = a.next, i = Ph(a, e);
      i === 0 ? (a.next = null, l === null ? Un = n : l.next = n, n === null && (Hn = l)) : (l = a, (t !== 0 || (i & 3) !== 0) && (hs = !0)), a = n;
    }
    Qt !== 0 && Qt !== 5 || Ri(t), ma !== 0 && (ma = 0);
  }
  function Ph(t, e) {
    for (var l = t.suspendedLanes, a = t.pingedLanes, n = t.expirationTimes, i = t.pendingLanes & -62914561; 0 < i; ) {
      var s = 31 - Pt(i), r = 1 << s, g = n[s];
      g === -1 ? ((r & l) === 0 || (r & a) !== 0) && (n[s] = tt(r, e)) : g <= e && (t.expiredLanes |= r), i &= ~r;
    }
    if (e = qt, l = _t, l = za(
      t,
      t === e ? l : 0,
      t.cancelPendingCommit !== null || t.timeoutHandle !== -1
    ), a = t.callbackNode, l === 0 || t === e && (Ct === 2 || Ct === 9) || t.cancelPendingCommit !== null)
      return a !== null && a !== null && Pn(a), t.callbackNode = null, t.callbackPriority = 0;
    if ((l & 3) === 0 || y(t, l)) {
      if (e = l & -l, e === t.callbackPriority) return e;
      switch (a !== null && Pn(a), Ls(l)) {
        case 2:
        case 8:
          l = lu;
          break;
        case 32:
          l = Ea;
          break;
        case 268435456:
          l = au;
          break;
        default:
          l = Ea;
      }
      return a = tm.bind(null, t), l = Fa(l, a), t.callbackPriority = e, t.callbackNode = l, e;
    }
    return a !== null && a !== null && Pn(a), t.callbackPriority = 2, t.callbackNode = null, 2;
  }
  function tm(t, e) {
    if (Qt !== 0 && Qt !== 5)
      return t.callbackNode = null, t.callbackPriority = 0, null;
    var l = t.callbackNode;
    if (ds() && t.callbackNode !== l)
      return null;
    var a = _t;
    return a = za(
      t,
      t === qt ? a : 0,
      t.cancelPendingCommit !== null || t.timeoutHandle !== -1
    ), a === 0 ? null : (Lh(t, a, e), Ph(t, ve()), t.callbackNode != null && t.callbackNode === l ? tm.bind(null, t) : null);
  }
  function em(t, e) {
    if (ds()) return null;
    Lh(t, e, !0);
  }
  function Rv() {
    Kv(function() {
      (At & 6) !== 0 ? Fa(
        eu,
        Dv
      ) : $h();
    });
  }
  function wo() {
    if (ma === 0) {
      var t = wa;
      t === 0 && (t = Jl, Jl <<= 1, (Jl & 261888) === 0 && (Jl = 256)), ma = t;
    }
    return ma;
  }
  function lm(t) {
    return t == null || typeof t == "symbol" || typeof t == "boolean" ? null : typeof t == "function" ? t : ou(t);
  }
  function Uv(t, e, l, a, n) {
    if (e === "submit" && l && l.stateNode === n) {
      var i = lm(
        (n[xe] || null).action
      ), s = a.submitter;
      s && (e = (e = s[xe] || null) ? lm(e.formAction) : s.getAttribute("formAction"), e !== null && (i = e, s = null));
      var r = new hu(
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
                if (ma !== 0) {
                  var g = new FormData(n, s);
                  Qc(
                    l,
                    {
                      pending: !0,
                      data: g,
                      method: n.method,
                      action: i
                    },
                    null,
                    g
                  );
                }
              } else
                typeof i == "function" && (r.preventDefault(), g = new FormData(n, s), Qc(
                  l,
                  {
                    pending: !0,
                    data: g,
                    method: n.method,
                    action: i
                  },
                  i,
                  g
                ));
            },
            currentTarget: n
          }
        ]
      });
    }
  }
  for (var qo = 0; qo < sc.length; qo++) {
    var Bo = sc[qo], Hv = Bo.toLowerCase(), wv = Bo[0].toUpperCase() + Bo.slice(1);
    al(
      Hv,
      "on" + wv
    );
  }
  al(jf, "onAnimationEnd"), al(Af, "onAnimationIteration"), al(Mf, "onAnimationStart"), al("dblclick", "onDoubleClick"), al("focusin", "onFocus"), al("focusout", "onBlur"), al(Z0, "onTransitionRun"), al(K0, "onTransitionStart"), al(J0, "onTransitionCancel"), al(Cf, "onTransitionEnd"), ln("onMouseEnter", ["mouseout", "mouseover"]), ln("onMouseLeave", ["mouseout", "mouseover"]), ln("onPointerEnter", ["pointerout", "pointerover"]), ln("onPointerLeave", ["pointerout", "pointerover"]), Na(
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
  var Ui = "abort canplay canplaythrough durationchange emptied encrypted ended error loadeddata loadedmetadata loadstart pause play playing progress ratechange resize seeked seeking stalled suspend timeupdate volumechange waiting".split(
    " "
  ), qv = new Set(
    "beforetoggle cancel close invalid load scroll scrollend toggle".split(" ").concat(Ui)
  );
  function am(t, e) {
    e = (e & 4) !== 0;
    for (var l = 0; l < t.length; l++) {
      var a = t[l], n = a.event;
      a = a.listeners;
      t: {
        var i = void 0;
        if (e)
          for (var s = a.length - 1; 0 <= s; s--) {
            var r = a[s], g = r.instance, T = r.currentTarget;
            if (r = r.listener, g !== i && n.isPropagationStopped())
              break t;
            i = r, n.currentTarget = T;
            try {
              i(n);
            } catch (A) {
              vu(A);
            }
            n.currentTarget = null, i = g;
          }
        else
          for (s = 0; s < a.length; s++) {
            if (r = a[s], g = r.instance, T = r.currentTarget, r = r.listener, g !== i && n.isPropagationStopped())
              break t;
            i = r, n.currentTarget = T;
            try {
              i(n);
            } catch (A) {
              vu(A);
            }
            n.currentTarget = null, i = g;
          }
      }
    }
  }
  function bt(t, e) {
    var l = e[Yr];
    l === void 0 && (l = e[Yr] = /* @__PURE__ */ new Set());
    var a = t + "__bubble";
    l.has(a) || (nm(e, t, 2, !1), l.add(a));
  }
  function Lo(t, e, l) {
    var a = 0;
    e && (a |= 4), nm(
      l,
      t,
      a,
      e
    );
  }
  var ms = "_reactListening" + Math.random().toString(36).slice(2);
  function Go(t) {
    if (!t[ms]) {
      t[ms] = !0, Xr.forEach(function(l) {
        l !== "selectionchange" && (qv.has(l) || Lo(l, !1, t), Lo(l, !0, t));
      });
      var e = t.nodeType === 9 ? t : t.ownerDocument;
      e === null || e[ms] || (e[ms] = !0, Lo("selectionchange", !1, e));
    }
  }
  function nm(t, e, l, a) {
    switch (Jm(e)) {
      case 2:
        var n = Ay;
        break;
      case 8:
        n = My;
        break;
      default:
        n = ur;
    }
    l = n.bind(
      null,
      e,
      l,
      t
    ), n = void 0, !Js || e !== "touchstart" && e !== "touchmove" && e !== "wheel" || (n = !0), a ? n !== void 0 ? t.addEventListener(e, l, {
      capture: !0,
      passive: n
    }) : t.addEventListener(e, l, !0) : n !== void 0 ? t.addEventListener(e, l, {
      passive: n
    }) : t.addEventListener(e, l, !1);
  }
  function Yo(t, e, l, a, n) {
    var i = a;
    if ((e & 1) === 0 && (e & 2) === 0 && a !== null)
      t: for (; ; ) {
        if (a === null) return;
        var s = a.tag;
        if (s === 3 || s === 4) {
          var r = a.stateNode.containerInfo;
          if (r === n) break;
          if (s === 4)
            for (s = a.return; s !== null; ) {
              var g = s.tag;
              if ((g === 3 || g === 4) && s.stateNode.containerInfo === n)
                return;
              s = s.return;
            }
          for (; r !== null; ) {
            if (s = Oa(r), s === null) return;
            if (g = s.tag, g === 5 || g === 6 || g === 26 || g === 27) {
              a = i = s;
              continue t;
            }
            r = r.parentNode;
          }
        }
        a = a.return;
      }
    af(function() {
      var T = i, A = Zs(l), w = [];
      t: {
        var E = Df.get(t);
        if (E !== void 0) {
          var j = hu, K = t;
          switch (t) {
            case "keypress":
              if (fu(l) === 0) break t;
            case "keydown":
            case "keyup":
              j = _0;
              break;
            case "focusin":
              K = "focus", j = Fs;
              break;
            case "focusout":
              K = "blur", j = Fs;
              break;
            case "beforeblur":
            case "afterblur":
              j = Fs;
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
              j = sf;
              break;
            case "drag":
            case "dragend":
            case "dragenter":
            case "dragexit":
            case "dragleave":
            case "dragover":
            case "dragstart":
            case "drop":
              j = o0;
              break;
            case "touchcancel":
            case "touchend":
            case "touchmove":
            case "touchstart":
              j = O0;
              break;
            case jf:
            case Af:
            case Mf:
              j = d0;
              break;
            case Cf:
              j = j0;
              break;
            case "scroll":
            case "scrollend":
              j = s0;
              break;
            case "wheel":
              j = M0;
              break;
            case "copy":
            case "cut":
            case "paste":
              j = m0;
              break;
            case "gotpointercapture":
            case "lostpointercapture":
            case "pointercancel":
            case "pointerdown":
            case "pointermove":
            case "pointerout":
            case "pointerover":
            case "pointerup":
              j = of;
              break;
            case "submit":
              j = T0;
              break;
            case "toggle":
            case "beforetoggle":
              j = D0;
          }
          var $ = (e & 4) !== 0, mt = !$ && (t === "scroll" || t === "scrollend"), x = $ ? E !== null ? E + "Capture" : null : E;
          $ = [];
          for (var b = T, N; b !== null; ) {
            var H = b;
            if (N = H.stateNode, H = H.tag, H !== 5 && H !== 26 && H !== 27 || N === null || x === null || (H = li(b, x), H != null && $.push(
              Hi(b, H, N)
            )), mt) break;
            b = b.return;
          }
          0 < $.length && (E = new j(
            E,
            K,
            null,
            l,
            A
          ), w.push({ event: E, listeners: $ }));
        }
      }
      if ((e & 7) === 0) {
        t: {
          if (j = t === "mouseover" || t === "pointerover", E = t === "mouseout" || t === "pointerout", j && l !== Xs && (K = l.relatedTarget || l.fromElement) && (Oa(K) || K[Pa]))
            break t;
          (E || j) && (K = A.window === A ? A : (j = A.ownerDocument) ? j.defaultView || j.parentWindow : window, E ? (j = l.relatedTarget || l.toElement, E = T, j = j ? Oa(j) : null, j !== null && (mt = m(j), $ = j.tag, j !== mt || $ !== 5 && $ !== 27 && $ !== 6) && (j = null)) : (E = null, j = T), E !== j && ($ = sf, H = "onMouseLeave", x = "onMouseEnter", b = "mouse", (t === "pointerout" || t === "pointerover") && ($ = of, H = "onPointerLeave", x = "onPointerEnter", b = "pointer"), mt = E == null ? K : ei(E), N = j == null ? K : ei(j), K = new $(
            H,
            b + "leave",
            E,
            l,
            A
          ), K.target = mt, K.relatedTarget = N, H = null, Oa(A) === T && ($ = new $(
            x,
            b + "enter",
            j,
            l,
            A
          ), $.target = N, $.relatedTarget = mt, H = $), mt = H, $ = E && j ? st(
            E,
            j,
            Bv
          ) : null, E !== null && im(
            w,
            K,
            E,
            $,
            !1
          ), j !== null && mt !== null && im(
            w,
            mt,
            j,
            $,
            !0
          )));
        }
        t: {
          if (E = T ? ei(T) : window, j = E.nodeName && E.nodeName.toLowerCase(), j === "select" || j === "input" && E.type === "file")
            var W = yf;
          else if (gf(E))
            if (pf)
              W = V0;
            else {
              W = G0;
              var Et = L0;
            }
          else
            j = E.nodeName, !j || j.toLowerCase() !== "input" || E.type !== "checkbox" && E.type !== "radio" ? T && Qs(T.elementType) && (W = yf) : W = Y0;
          if (W && (W = W(t, T))) {
            vf(
              w,
              W,
              l,
              A
            );
            break t;
          }
          Et && Et(t, E, T);
        }
        switch (Et = T ? ei(T) : window, t) {
          case "focusin":
            (gf(Et) || Et.contentEditable === "true") && (on = Et, nc = T, ri = null);
            break;
          case "focusout":
            ri = nc = on = null;
            break;
          case "mousedown":
            ic = !0;
            break;
          case "contextmenu":
          case "mouseup":
          case "dragend":
            ic = !1, Of(w, l, A);
            break;
          case "selectionchange":
            if (X0) break;
          case "keydown":
          case "keyup":
            Of(w, l, A);
        }
        var ut;
        if (Ps)
          t: {
            switch (t) {
              case "compositionstart":
                var ct = "onCompositionStart";
                break t;
              case "compositionend":
                ct = "onCompositionEnd";
                break t;
              case "compositionupdate":
                ct = "onCompositionUpdate";
                break t;
            }
            ct = void 0;
          }
        else
          cn ? hf(t, l) && (ct = "onCompositionEnd") : t === "keydown" && l.keyCode === 229 && (ct = "onCompositionStart");
        ct && (rf && l.locale !== "ko" && (cn || ct !== "onCompositionStart" ? ct === "onCompositionEnd" && cn && (ut = nf()) : (Il = A, ks = "value" in Il ? Il.value : Il.textContent, cn = !0)), Et = gs(T, ct), 0 < Et.length && (ct = new cf(
          ct,
          t,
          null,
          l,
          A
        ), w.push({ event: ct, listeners: Et }), ut ? ct.data = ut : (ut = mf(l), ut !== null && (ct.data = ut)))), (ut = U0 ? H0(t, l) : w0(t, l)) && (ct = gs(T, "onBeforeInput"), 0 < ct.length && (Et = new cf(
          "onBeforeInput",
          "beforeinput",
          null,
          l,
          A
        ), w.push({
          event: Et,
          listeners: ct
        }), Et.data = ut)), Uv(
          w,
          t,
          T,
          l,
          A
        );
      }
      am(w, e);
    });
  }
  function Hi(t, e, l) {
    return {
      instance: t,
      listener: e,
      currentTarget: l
    };
  }
  function gs(t, e) {
    for (var l = e + "Capture", a = []; t !== null; ) {
      var n = t, i = n.stateNode;
      if (n = n.tag, n !== 5 && n !== 26 && n !== 27 || i === null || (n = li(t, l), n != null && a.unshift(
        Hi(t, n, i)
      ), n = li(t, e), n != null && a.push(
        Hi(t, n, i)
      )), t.tag === 3) return a;
      t = t.return;
    }
    return [];
  }
  function Bv(t) {
    if (t === null) return null;
    do
      t = t.return;
    while (t && t.tag !== 5 && t.tag !== 27);
    return t || null;
  }
  function im(t, e, l, a, n) {
    for (var i = e._reactName, s = []; l !== null && l !== a; ) {
      var r = l, g = r.alternate, T = r.stateNode;
      if (r = r.tag, g !== null && g === a) break;
      r !== 5 && r !== 26 && r !== 27 || T === null || (g = T, n ? (T = li(l, i), T != null && s.unshift(
        Hi(l, T, g)
      )) : n || (T = li(l, i), T != null && s.push(
        Hi(l, T, g)
      ))), l = l.return;
    }
    s.length !== 0 && t.push({ event: e, listeners: s });
  }
  var Lv = /\r\n?/g, Gv = /\u0000|\uFFFD/g;
  function um(t) {
    return (typeof t == "string" ? t : "" + t).replace(Lv, `
`).replace(Gv, "");
  }
  function sm(t, e) {
    return e = um(e), um(t) === e;
  }
  function Rt(t, e, l, a, n, i) {
    switch (l) {
      case "children":
        if (typeof a == "string")
          e === "body" || e === "textarea" && a === "" || nn(t, a);
        else if (typeof a == "number" || typeof a == "bigint")
          e !== "body" && nn(t, "" + a);
        else return;
        break;
      case "className":
        cu(t, "class", a);
        break;
      case "tabIndex":
        cu(t, "tabindex", a);
        break;
      case "dir":
      case "role":
      case "viewBox":
      case "width":
      case "height":
        cu(t, l, a);
        break;
      case "style":
        ef(t, a, i);
        return;
      case "data":
        if (e !== "object") {
          cu(t, "data", a);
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
        a = ou(a), t.setAttribute(l, a);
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
          typeof i == "function" && (l === "formAction" ? (e !== "input" && Rt(t, e, "name", n.name, n, null), Rt(
            t,
            e,
            "formEncType",
            n.formEncType,
            n,
            null
          ), Rt(
            t,
            e,
            "formMethod",
            n.formMethod,
            n,
            null
          ), Rt(
            t,
            e,
            "formTarget",
            n.formTarget,
            n,
            null
          )) : (Rt(t, e, "encType", n.encType, n, null), Rt(t, e, "method", n.method, n, null), Rt(t, e, "target", n.target, n, null)));
        if (a == null || typeof a == "symbol" || typeof a == "boolean") {
          t.removeAttribute(l);
          break;
        }
        a = ou(a), t.setAttribute(l, a);
        break;
      case "onClick":
        a != null && (t.onclick = dl);
        return;
      case "onScroll":
        a != null && bt("scroll", t);
        return;
      case "onScrollEnd":
        a != null && bt("scrollend", t);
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
        l = ou(a), t.setAttributeNS(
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
        bt("beforetoggle", t), bt("toggle", t), su(t, "popover", a);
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
        su(t, "is", a);
        break;
      case "innerText":
      case "textContent":
        return;
      default:
        if (!(2 < l.length) || l[0] !== "o" && l[0] !== "O" || l[1] !== "n" && l[1] !== "N")
          l = i0.get(l) || l, su(t, l, a);
        else return;
    }
    jt = !0;
  }
  function Vo(t, e, l, a, n, i) {
    switch (l) {
      case "style":
        ef(t, a, i);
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
        a != null && bt("scroll", t);
        return;
      case "onScrollEnd":
        a != null && bt("scrollend", t);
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
        if (!Zr.hasOwnProperty(l))
          t: {
            if (l[0] === "o" && l[1] === "n" && (n = l.endsWith("Capture"), i = l.slice(2, n ? l.length - 7 : void 0), e = t[xe] || null, e = e != null ? e[l] : null, typeof e == "function" && t.removeEventListener(i, e, n), typeof a == "function")) {
              typeof e != "function" && e !== null && (l in t ? t[l] = null : t.hasAttribute(l) && t.removeAttribute(l)), t.addEventListener(i, a, n);
              break t;
            }
            jt = !0, l in t ? t[l] = a : a === !0 ? t.setAttribute(l, "") : su(t, l, a);
          }
        return;
    }
    jt = !0;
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
        bt("error", t), bt("load", t);
        var a = !1, n = !1, i;
        for (i in l)
          if (l.hasOwnProperty(i)) {
            var s = l[i];
            if (s != null)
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
                  Rt(t, e, i, s, l, null);
              }
          }
        n && Rt(t, e, "srcSet", l.srcSet, l, null), a && Rt(t, e, "src", l.src, l, null);
        return;
      case "input":
        bt("invalid", t);
        var r = i = s = n = null, g = null, T = null;
        for (a in l)
          if (l.hasOwnProperty(a)) {
            var A = l[a];
            if (A != null)
              switch (a) {
                case "name":
                  n = A;
                  break;
                case "type":
                  s = A;
                  break;
                case "checked":
                  g = A;
                  break;
                case "defaultChecked":
                  T = A;
                  break;
                case "value":
                  i = A;
                  break;
                case "defaultValue":
                  r = A;
                  break;
                case "children":
                case "dangerouslySetInnerHTML":
                  if (A != null)
                    throw Error(u(137, e));
                  break;
                default:
                  Rt(t, e, a, A, l, null);
              }
          }
        Fr(
          t,
          i,
          r,
          g,
          T,
          s,
          n,
          !1
        );
        return;
      case "select":
        bt("invalid", t), a = s = i = null;
        for (n in l)
          if (l.hasOwnProperty(n) && (r = l[n], r != null))
            switch (n) {
              case "value":
                i = r;
                break;
              case "defaultValue":
                s = r;
                break;
              case "multiple":
                a = r;
              default:
                Rt(t, e, n, r, l, null);
            }
        e = i, l = s, t.multiple = !!a, e != null ? an(t, !!a, e, !1) : l != null && an(t, !!a, l, !0);
        return;
      case "textarea":
        bt("invalid", t), i = n = a = null;
        for (s in l)
          if (l.hasOwnProperty(s) && (r = l[s], r != null))
            switch (s) {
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
                Rt(t, e, s, r, l, null);
            }
        Pr(t, a, n, i);
        return;
      case "option":
        for (g in l)
          if (l.hasOwnProperty(g) && (a = l[g], a != null))
            switch (g) {
              case "selected":
                t.selected = a && typeof a != "function" && typeof a != "symbol";
                break;
              default:
                Rt(t, e, g, a, l, null);
            }
        return;
      case "dialog":
        bt("beforetoggle", t), bt("toggle", t), bt("cancel", t), bt("close", t);
        break;
      case "iframe":
      case "object":
        bt("load", t);
        break;
      case "video":
      case "audio":
        for (a = 0; a < Ui.length; a++)
          bt(Ui[a], t);
        break;
      case "image":
        bt("error", t), bt("load", t);
        break;
      case "details":
        bt("toggle", t);
        break;
      case "embed":
      case "source":
      case "link":
        bt("error", t), bt("load", t);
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
        for (T in l)
          if (l.hasOwnProperty(T) && (a = l[T], a != null))
            switch (T) {
              case "children":
              case "dangerouslySetInnerHTML":
                throw Error(u(137, e));
              default:
                Rt(t, e, T, a, l, null);
            }
        return;
      default:
        if (Qs(e)) {
          for (A in l)
            l.hasOwnProperty(A) && (a = l[A], a !== void 0 && Vo(
              t,
              e,
              A,
              a,
              l,
              void 0
            ));
          return;
        }
    }
    for (r in l)
      l.hasOwnProperty(r) && (a = l[r], a != null && Rt(t, e, r, a, l, null));
  }
  var Yv = {};
  function Vv(t, e, l, a) {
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
        var n = null, i = null, s = null, r = null, g = null, T = null, A = null;
        for (j in l) {
          var w = l[j];
          if (l.hasOwnProperty(j) && w != null)
            switch (j) {
              case "checked":
                break;
              case "value":
                break;
              case "defaultValue":
                g = w;
              default:
                a.hasOwnProperty(j) || Rt(t, e, j, null, a, w);
            }
        }
        for (var E in a) {
          var j = a[E];
          if (w = l[E], a.hasOwnProperty(E) && (j != null || w != null))
            switch (E) {
              case "type":
                j !== w && (jt = !0), i = j;
                break;
              case "name":
                j !== w && (jt = !0), n = j;
                break;
              case "checked":
                j !== w && (jt = !0), T = j;
                break;
              case "defaultChecked":
                j !== w && (jt = !0), A = j;
                break;
              case "value":
                j !== w && (jt = !0), s = j;
                break;
              case "defaultValue":
                j !== w && (jt = !0), r = j;
                break;
              case "children":
              case "dangerouslySetInnerHTML":
                if (j != null)
                  throw Error(u(137, e));
                break;
              default:
                j !== w && Rt(
                  t,
                  e,
                  E,
                  j,
                  a,
                  w
                );
            }
        }
        Ys(
          t,
          s,
          r,
          g,
          T,
          A,
          i,
          n
        );
        return;
      case "select":
        j = s = r = E = null;
        for (i in l)
          if (g = l[i], l.hasOwnProperty(i) && g != null)
            switch (i) {
              case "value":
                break;
              case "multiple":
                j = g;
              default:
                a.hasOwnProperty(i) || Rt(
                  t,
                  e,
                  i,
                  null,
                  a,
                  g
                );
            }
        for (n in a)
          if (i = a[n], g = l[n], a.hasOwnProperty(n) && (i != null || g != null))
            switch (n) {
              case "value":
                i !== g && (jt = !0), E = i;
                break;
              case "defaultValue":
                i !== g && (jt = !0), r = i;
                break;
              case "multiple":
                i !== g && (jt = !0), s = i;
              default:
                i !== g && Rt(
                  t,
                  e,
                  n,
                  i,
                  a,
                  g
                );
            }
        e = r, l = s, a = j, E != null ? an(t, !!l, E, !1) : !!a != !!l && (e != null ? an(t, !!l, e, !0) : an(t, !!l, l ? [] : "", !1));
        return;
      case "textarea":
        j = E = null;
        for (r in l)
          if (n = l[r], l.hasOwnProperty(r) && n != null && !a.hasOwnProperty(r))
            switch (r) {
              case "value":
                break;
              case "children":
                break;
              default:
                Rt(t, e, r, null, a, n);
            }
        for (s in a)
          if (n = a[s], i = l[s], a.hasOwnProperty(s) && (n != null || i != null))
            switch (s) {
              case "value":
                n !== i && (jt = !0), E = n;
                break;
              case "defaultValue":
                n !== i && (jt = !0), j = n;
                break;
              case "children":
                break;
              case "dangerouslySetInnerHTML":
                if (n != null) throw Error(u(91));
                break;
              default:
                n !== i && Rt(t, e, s, n, a, i);
            }
        $r(t, E, j);
        return;
      case "option":
        for (var K in l)
          if (E = l[K], l.hasOwnProperty(K) && E != null && !a.hasOwnProperty(K))
            switch (K) {
              case "selected":
                t.selected = !1;
                break;
              default:
                Rt(
                  t,
                  e,
                  K,
                  null,
                  a,
                  E
                );
            }
        for (g in a)
          if (E = a[g], j = l[g], a.hasOwnProperty(g) && E !== j && (E != null || j != null))
            switch (g) {
              case "selected":
                E !== j && (jt = !0), t.selected = E && typeof E != "function" && typeof E != "symbol";
                break;
              default:
                Rt(
                  t,
                  e,
                  g,
                  E,
                  a,
                  j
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
        for (var $ in l)
          E = l[$], l.hasOwnProperty($) && E != null && !a.hasOwnProperty($) && Rt(t, e, $, null, a, E);
        for (T in a)
          if (E = a[T], j = l[T], a.hasOwnProperty(T) && E !== j && (E != null || j != null))
            switch (T) {
              case "children":
              case "dangerouslySetInnerHTML":
                if (E != null)
                  throw Error(u(137, e));
                break;
              default:
                Rt(
                  t,
                  e,
                  T,
                  E,
                  a,
                  j
                );
            }
        return;
      default:
        if (Qs(e)) {
          for (var mt in l)
            E = l[mt], l.hasOwnProperty(mt) && E !== void 0 && !a.hasOwnProperty(mt) && Vo(
              t,
              e,
              mt,
              void 0,
              a,
              E
            );
          for (A in a)
            E = a[A], j = l[A], !a.hasOwnProperty(A) || E === j || E === void 0 && j === void 0 || Vo(
              t,
              e,
              A,
              E,
              a,
              j
            );
          return;
        }
    }
    for (var x in l)
      E = l[x], l.hasOwnProperty(x) && E != null && !a.hasOwnProperty(x) && Rt(t, e, x, null, a, E);
    for (w in a)
      E = a[w], j = l[w], !a.hasOwnProperty(w) || E === j || E == null && j == null || Rt(t, e, w, E, a, j);
  }
  function cm(t) {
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
  function Qv() {
    if (typeof performance.getEntriesByType == "function") {
      for (var t = 0, e = 0, l = performance.getEntriesByType("resource"), a = 0; a < l.length; a++) {
        var n = l[a], i = n.transferSize, s = n.initiatorType, r = n.duration;
        if (i && r && cm(s)) {
          for (s = 0, r = n.responseEnd, a += 1; a < l.length; a++) {
            var g = l[a], T = g.startTime;
            if (T > r) break;
            var A = g.transferSize, w = g.initiatorType;
            A && cm(w) && (g = g.responseEnd, s += A * (g < r ? 1 : (r - T) / (g - T)));
          }
          if (--a, e += 8 * (i + s) / (n.duration / 1e3), t++, 10 < t) break;
        }
      }
      if (0 < t) return e / t / 1e6;
    }
    return navigator.connection && (t = navigator.connection.downlink, typeof t == "number") ? t : 5;
  }
  var Qo = null, Xo = null;
  function wi(t) {
    return t.nodeType === 9 ? t : t.ownerDocument;
  }
  function om(t) {
    switch (t) {
      case "http://www.w3.org/2000/svg":
        return 1;
      case "http://www.w3.org/1998/Math/MathML":
        return 2;
      default:
        return 0;
    }
  }
  function rm(t, e) {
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
  function fm(t, e, l, a) {
    return l = wi(
      l
    ).createElement(t), l[ce] = a, l[xe] = e, he(l, t, e), le(l), l;
  }
  function Zo(t, e) {
    return t === "textarea" || t === "noscript" || typeof e.children == "string" || typeof e.children == "number" || typeof e.children == "bigint" || typeof e.dangerouslySetInnerHTML == "object" && e.dangerouslySetInnerHTML !== null && e.dangerouslySetInnerHTML.__html != null;
  }
  var Ko = null;
  function Xv() {
    var t = window.event;
    return t && t.type === "popstate" ? t === Ko ? !1 : (Ko = t, !0) : (Ko = null, !1);
  }
  var Jo = typeof setTimeout == "function" ? setTimeout : void 0, Zv = typeof clearTimeout == "function" ? clearTimeout : void 0, dm = typeof Promise == "function" ? Promise : void 0, hm = typeof requestAnimationFrame == "function" ? requestAnimationFrame : Jo, Kv = typeof queueMicrotask == "function" ? queueMicrotask : typeof dm < "u" ? function(t) {
    return dm.resolve(null).then(t).catch(Jv);
  } : Jo;
  function Jv(t) {
    setTimeout(function() {
      throw t;
    });
  }
  function ga(t) {
    return t === "head";
  }
  function mm(t, e) {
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
          er(
            t.ownerDocument.documentElement
          );
        else if (l === "head") {
          l = t.ownerDocument.head, er(l);
          for (var i = l.firstChild; i; ) {
            var s = i.nextSibling, r = i.nodeName;
            i[ti] || r === "SCRIPT" || r === "STYLE" || r === "LINK" && i.rel.toLowerCase() === "stylesheet" || l.removeChild(i), i = s;
          }
        } else
          l === "body" && er(t.ownerDocument.body);
      l = n;
    } while (l);
    Vn(e);
  }
  function gm(t, e) {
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
  function vm(t, e, l) {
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
  function ym(t, e) {
    t = t.style, e = e.style;
    var l = e != null ? e.hasOwnProperty("viewTransitionName") ? e.viewTransitionName : e.hasOwnProperty("view-transition-name") ? e["view-transition-name"] : null : null;
    t.viewTransitionName = l == null || typeof l == "boolean" ? "" : ("" + l).trim(), l = e != null ? e.hasOwnProperty("viewTransitionClass") ? e.viewTransitionClass : e.hasOwnProperty("view-transition-class") ? e["view-transition-class"] : null : null, t.viewTransitionClass = l == null || typeof l == "boolean" ? "" : ("" + l).trim(), t.display === "inline-block" && (e == null ? t.display = t.margin = "" : (l = e.display, t.display = l == null || typeof l == "boolean" ? "" : l, l = e.margin, l != null ? t.margin = l : (l = e.hasOwnProperty("marginTop") ? e.marginTop : e["margin-top"], t.marginTop = l == null || typeof l == "boolean" ? "" : l, e = e.hasOwnProperty("marginBottom") ? e.marginBottom : e["margin-bottom"], t.marginBottom = e == null || typeof e == "boolean" ? "" : e)));
  }
  function kv(t, e, l) {
    return l = l.ownerDocument.defaultView, {
      rect: t,
      abs: e.position === "absolute" || e.position === "fixed",
      clip: e.clipPath !== "none" || e.overflow !== "visible" || e.filter !== "none" || e.mask !== "none" || e.mask !== "none" || e.borderRadius !== "0px",
      view: 0 <= t.bottom && 0 <= t.right && t.top <= l.innerHeight && t.left <= l.innerWidth
    };
  }
  function ko(t) {
    var e = t.getBoundingClientRect(), l = getComputedStyle(t);
    return kv(e, l, t);
  }
  function Iv(t) {
    return t.documentElement.clientHeight;
  }
  function Wv(t) {
    this.addEventListener("load", t), this.addEventListener("error", t);
  }
  function Fv(t, e, l, a, n, i, s, r, g) {
    var T = e.nodeType === 9 ? e : e.ownerDocument;
    try {
      var A = T.startViewTransition({
        update: function() {
          var E = T.defaultView, j = E.navigation && E.navigation.transition, K = T.fonts.status;
          a();
          var $ = [];
          if (K === "loaded" && (Iv(T), T.fonts.status === "loading" && $.push(T.fonts.ready)), K = $.length, t !== null)
            for (var mt = t.suspenseyImages, x = 0, b = 0; b < mt.length; b++) {
              var N = mt[b];
              if (!N.complete) {
                var H = N.getBoundingClientRect();
                if (0 < H.bottom && 0 < H.right && H.top < E.innerHeight && H.left < E.innerWidth) {
                  if (x += Bm(N), x > ps) {
                    $.length = K;
                    break;
                  }
                  N = new Promise(
                    Wv.bind(N)
                  ), $.push(N);
                }
              }
            }
          if (0 < $.length)
            return E = Promise.race([
              Promise.all($),
              new Promise(function(W) {
                return setTimeout(W, 500);
              })
            ]).then(n, n), (j ? Promise.allSettled([j.finished, E]) : E).then(i, i);
          if (n(), j)
            return j.finished.then(
              i,
              i
            );
          i();
        },
        types: l
      });
      T.__reactViewTransition = A;
      var w = [];
      return A.ready.then(
        function() {
          for (var E = T.documentElement.getAnimations({
            subtree: !0
          }), j = 0; j < E.length; j++) {
            var K = E[j], $ = K.effect, mt = $.pseudoElement;
            if (mt != null && mt.startsWith("::view-transition")) {
              w.push(K), K = $.getKeyframes();
              for (var x = mt = void 0, b = !0, N = 0; N < K.length; N++) {
                var H = K[N], W = H.width;
                if (mt === void 0) mt = W;
                else if (mt !== W) {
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
              b && mt !== void 0 && x !== void 0 && ($.setKeyframes(K), b = getComputedStyle(
                $.target,
                $.pseudoElement
              ), b.width !== mt || b.height !== x) && (b = K[0], b.width = mt, b.height = x, b = K[K.length - 1], b.width = mt, b.height = x, $.setKeyframes(K));
            }
          }
          s();
        },
        function(E) {
          T.__reactViewTransition === A && (T.__reactViewTransition = null);
          try {
            if (typeof E == "object" && E !== null)
              switch (E.name) {
                case "InvalidStateError":
                  (E.message === "View transition was skipped because document visibility state is hidden." || E.message === "Skipping view transition because document visibility state has become hidden." || E.message === "Skipping view transition because viewport size changed." || E.message === "Transition was aborted because of invalid state") && (E = null);
              }
            E !== null && g(E);
          } finally {
            a(), n(), s();
          }
        }
      ), A.finished.finally(function() {
        for (var E = 0; E < w.length; E++)
          w[E].cancel();
        T.__reactViewTransition === A && (T.__reactViewTransition = null), r();
      }), A;
    } catch {
      return a(), n(), s(), null;
    }
  }
  function Ja(t, e) {
    this._scope = document.documentElement, this._selector = "::view-transition-" + t + "(" + e + ")";
  }
  Ja.prototype.animate = function(t, e) {
    return e = typeof e == "number" ? { duration: e } : F({}, e), e.pseudoElement = this._selector, this._scope.animate(t, e);
  }, Ja.prototype.getAnimations = function() {
    for (var t = this._scope, e = this._selector, l = t.getAnimations({ subtree: !0 }), a = [], n = 0; n < l.length; n++) {
      var i = l[n].effect;
      i !== null && i.target === t && i.pseudoElement === e && a.push(l[n]);
    }
    return a;
  }, Ja.prototype.getComputedStyle = function() {
    return getComputedStyle(this._scope, this._selector);
  };
  function pm(t) {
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
      if (bm(i, t, e, l) === -1) {
        var s = this, r = e;
        l != null && typeof l != "boolean" && l.once === !0 && (r = function(g) {
          s.removeEventListener(
            t,
            e,
            l
          ), typeof e == "function" ? e.call(this, g) : e.handleEvent(g);
        }), a !== null && (n = s.removeEventListener.bind(
          s,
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
          $v,
          t,
          r,
          a
        );
      }
      this._eventListeners = i;
    }
  };
  function $v(t, e, l, a) {
    return R(t).addEventListener(
      e,
      l,
      a
    ), !1;
  }
  Be.prototype.removeEventListener = function(t, e, l) {
    var a = this._eventListeners;
    if (a !== null && (e = bm(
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
        Pv,
        t,
        l,
        n
      ), a.splice(e, 1), i !== null && i();
    }
  };
  function Pv(t, e, l, a) {
    return R(t).removeEventListener(
      e,
      l,
      a
    ), !1;
  }
  function wn(t) {
    return t != null && typeof t != "boolean" && (t.once === !0 || t.signal instanceof AbortSignal) ? { capture: t.capture, passive: t.passive } : t;
  }
  function Sm(t) {
    return t == null ? "c=0" : typeof t == "boolean" ? "c=" + (t ? "1" : "0") : "c=" + (t.capture ? "1" : "0");
  }
  function bm(t, e, l, a) {
    if (t.length === 0) return -1;
    a = Sm(a);
    for (var n = 0; n < t.length; n++) {
      var i = t[n];
      if (i.type === e && i.listener === l && Sm(i.optionsOrUseCapture) === a)
        return n;
    }
    return -1;
  }
  Be.prototype.dispatchEvent = function(t) {
    var e = D(
      this._fragmentFiber
    );
    if (e === null) return !0;
    e = R(e);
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
      _m,
      t,
      void 0,
      void 0
    );
  };
  function _m(t, e) {
    return t.tag === 6 ? !1 : (t = R(t), fy(t, e));
  }
  Be.prototype.focusLast = function(t) {
    var e = [];
    p(
      this._fragmentFiber.child,
      !0,
      Io,
      e,
      void 0,
      void 0
    );
    for (var l = e.length - 1; 0 <= l && !_m(e[l], t); l--) ;
  };
  function Io(t, e) {
    return e.push(t), !1;
  }
  Be.prototype.blur = function() {
    var t = D(
      this._fragmentFiber
    );
    t !== null && (t = R(t), t = wi(t).activeElement, t !== null && p(
      this._fragmentFiber.child,
      !1,
      ty,
      t,
      void 0,
      void 0
    ));
  };
  function ty(t, e) {
    return t.tag === 6 ? !1 : (t = R(t), t === e || t.contains(e) ? (e.blur(), !0) : !1);
  }
  Be.prototype.observeUsing = function(t) {
    this._observers === null && (this._observers = /* @__PURE__ */ new Set()), this._observers.add(t), p(
      this._fragmentFiber.child,
      !1,
      ey,
      t,
      void 0,
      void 0
    );
  };
  function ey(t, e) {
    return t.tag === 6 || (t = R(t), e.observe(t)), !1;
  }
  Be.prototype.unobserveUsing = function(t) {
    var e = this._observers;
    if (e !== null && e.has(t)) {
      e.delete(t), p(
        this._fragmentFiber.child,
        !1,
        ly,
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
  function ly(t, e) {
    return t.tag === 6 || (t = R(t), e.unobserve(t)), !1;
  }
  var cl = [], Wo = !1;
  function ay(t, e, l) {
    cl.push({
      fragmentInstance: t,
      observer: e,
      instance: l
    }), Wo || (Wo = !0, dy(function() {
      Wo = !1;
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
      ny,
      t,
      void 0,
      void 0
    ), t;
  };
  function ny(t, e) {
    if (t.tag === 6) {
      t = t.stateNode;
      var l = t.ownerDocument.createRange();
      l.selectNodeContents(t), e.push.apply(e, l.getClientRects());
    } else
      t = R(t), e.push.apply(e, t.getClientRects());
    return !1;
  }
  Be.prototype.getRootNode = function(t) {
    var e = D(
      this._fragmentFiber
    );
    return e === null ? this : R(e).getRootNode(t);
  }, Be.prototype.compareDocumentPosition = function(t) {
    var e = D(
      this._fragmentFiber
    );
    if (e === null) return Node.DOCUMENT_POSITION_DISCONNECTED;
    var l = [];
    p(
      this._fragmentFiber.child,
      !1,
      Io,
      l,
      void 0,
      void 0
    );
    var a = R(e);
    if (l.length === 0) {
      if (l = a, Y(this._fragmentFiber)) {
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
      return l === t ? n = Node.DOCUMENT_POSITION_CONTAINS : a & Node.DOCUMENT_POSITION_CONTAINED_BY && (l = q(e)[1], l === null ? n = Node.DOCUMENT_POSITION_PRECEDING : (t = R(l).compareDocumentPosition(
        t
      ), n = t === 0 || t & Node.DOCUMENT_POSITION_FOLLOWING ? Node.DOCUMENT_POSITION_FOLLOWING : Node.DOCUMENT_POSITION_PRECEDING)), n |= Node.DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC;
    }
    e = R(l[0]), n = R(l[l.length - 1]);
    var i = Y(this._fragmentFiber) ? e.parentElement : a;
    if (i == null)
      return Node.DOCUMENT_POSITION_DISCONNECTED;
    a = i.compareDocumentPosition(e) & Node.DOCUMENT_POSITION_CONTAINED_BY, i = i.compareDocumentPosition(n) & Node.DOCUMENT_POSITION_CONTAINED_BY;
    var s = e.compareDocumentPosition(t), r = n.compareDocumentPosition(t), g = s & Node.DOCUMENT_POSITION_CONTAINED_BY || r & Node.DOCUMENT_POSITION_CONTAINED_BY;
    return r = a && i && s & Node.DOCUMENT_POSITION_FOLLOWING && r & Node.DOCUMENT_POSITION_PRECEDING, e = a && e === t || i && n === t || g || r ? Node.DOCUMENT_POSITION_CONTAINED_BY : !a && e === t || !i && n === t ? Node.DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC : s, e & Node.DOCUMENT_POSITION_DISCONNECTED || e & Node.DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC || iy(
      e,
      this._fragmentFiber,
      l[0],
      l[l.length - 1],
      t
    ) ? e : Node.DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC;
  };
  function iy(t, e, l, a, n) {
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
        for (i = e, e = D(e); i !== null; ) {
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
    return t & Node.DOCUMENT_POSITION_PRECEDING ? ((e = !!i) && !(e = i === l) && (e = st(
      l,
      i,
      k
    ), e === null ? e = !1 : (p(
      e,
      !0,
      Q,
      i,
      l
    ), i = J, J = null, e = i !== null)), e) : t & Node.DOCUMENT_POSITION_FOLLOWING ? ((e = !!i) && !(e = i === a) && (e = st(
      a,
      i,
      k
    ), e === null ? e = !1 : (p(
      e,
      !0,
      U,
      i,
      a
    ), i = J, M = J = null, e = i !== null)), e) : !1;
  }
  function Em(t, e) {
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
      Io,
      e,
      void 0,
      void 0
    );
    var l = t !== !1;
    if (e.length === 0) {
      var a = q(
        this._fragmentFiber
      );
      if (a = l ? a[1] || a[0] || D(this._fragmentFiber) : a[0] || a[1], a === null) return;
      if (a.tag === 6) {
        t = R(a), Em(t, l);
        return;
      }
      if (a = R(a), a.nodeType !== 9) {
        if (a.nodeType === 11) {
          l = "host" in a ? a.host : null, l !== null && l.scrollIntoView(t);
          return;
        }
        a.scrollIntoView(t);
      }
    }
    for (a = l ? e.length - 1 : 0; a !== (l ? -1 : e.length); ) {
      var n = e[a];
      n.tag === 6 ? (n = R(n), Em(n, l)) : R(n).scrollIntoView(t), a += l ? -1 : 1;
    }
  };
  function uy(t, e) {
    return t = R(t), xm(t, e), !1;
  }
  function xm(t, e) {
    t.reactFragments == null && (t.reactFragments = /* @__PURE__ */ new Set()), t.reactFragments.add(e);
  }
  function Tm(t, e) {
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
      for (var s = 0, r = 0; r < cl.length; r++) {
        var g = cl[r];
        (g.fragmentInstance !== e || g.observer !== i || g.instance !== t) && (cl[s++] = g);
      }
      cl.length = s, i.observe(t);
    }), xm(t, e));
  }
  function sy(t, e) {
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
      typeof i.rootMargin == "string" ? ay(
        e,
        i,
        t
      ) : i.unobserve(t);
    }), t.reactFragments != null && t.reactFragments.delete(e));
  }
  function Fo(t) {
    var e = t.firstChild;
    for (e && e.nodeType === 10 && (e = e.nextSibling); e; ) {
      var l = e;
      switch (e = e.nextSibling, l.nodeName) {
        case "HTML":
        case "HEAD":
        case "BODY":
          Fo(l), uu(l);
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
  function cy(t, e, l, a) {
    for (; t.nodeType === 1; ) {
      var n = l;
      if (t.nodeName.toLowerCase() !== e.toLowerCase()) {
        if (!a && (t.nodeName !== "INPUT" || t.type !== "hidden"))
          break;
      } else if (a) {
        if (!t[ti])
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
  function oy(t, e, l) {
    if (e === "") return null;
    for (; t.nodeType !== 3; )
      if ((t.nodeType !== 1 || t.nodeName !== "INPUT" || t.type !== "hidden") && !l || (t = We(t.nextSibling), t === null)) return null;
    return t;
  }
  function zm(t, e) {
    for (; t.nodeType !== 8; )
      if ((t.nodeType !== 1 || t.nodeName !== "INPUT" || t.type !== "hidden") && !e || (t = We(t.nextSibling), t === null)) return null;
    return t;
  }
  function $o(t) {
    return t.data === "$?" || t.data === "$~";
  }
  function Po(t) {
    return t.data === "$!" || t.data === "$?" && t.ownerDocument.readyState !== "loading";
  }
  function ry(t, e) {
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
  var tr = null;
  function Om(t) {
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
  function Nm(t) {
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
  function fy(t, e) {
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
  function dy(t) {
    hm(function() {
      hm(function(e) {
        return t(e);
      });
    });
  }
  function jm(t, e, l) {
    switch (e = wi(l), t) {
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
  function Am(t, e, l) {
    for (var a in l) {
      var n = l[a];
      l.hasOwnProperty(a) && n != null && Rt(t, e, a, null, Yv, n);
    }
    l.dangerouslySetInnerHTML != null && (t.textContent = ""), t.onclick === dl && (t.onclick = null), uu(t);
  }
  function er(t) {
    for (var e = t.attributes; e.length; )
      t.removeAttributeNode(e[0]);
    uu(t);
  }
  var Fe = /* @__PURE__ */ new Map(), Mm = /* @__PURE__ */ new Set();
  function qi(t) {
    if (typeof t.getRootNode == "function") {
      var e = t.getRootNode();
      if (e.nodeType === 9 || e.nodeType === 11) return e;
    }
    return t.nodeType === 9 ? t : t.ownerDocument;
  }
  var Vl = ot.d;
  ot.d = {
    f: hy,
    r: my,
    D: gy,
    C: vy,
    L: yy,
    m: py,
    X: by,
    S: Sy,
    M: _y
  };
  function hy() {
    var t = Vl.f(), e = os();
    return t || e;
  }
  function my(t) {
    var e = tn(t);
    e !== null && e.tag === 5 && e.type === "form" ? Dd(e) : Vl.r(t);
  }
  var qn = typeof document > "u" ? null : document;
  function Cm(t, e, l) {
    var a = qn;
    if (a && typeof e == "string" && e) {
      var n = Qe(e);
      n = 'link[rel="' + t + '"][href="' + n + '"]', typeof l == "string" && (n += '[crossorigin="' + l + '"]'), Mm.has(n) || (Mm.add(n), t = { rel: t, crossOrigin: l, href: e }, a.querySelector(n) === null && (e = a.createElement("link"), he(e, "link", t), le(e), a.head.appendChild(e)));
    }
  }
  function gy(t) {
    Vl.D(t), Cm("dns-prefetch", t, null);
  }
  function vy(t, e) {
    Vl.C(t, e), Cm("preconnect", t, e);
  }
  function yy(t, e, l) {
    Vl.L(t, e, l);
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
      if (!(Fe.has(i) || (t = F(
        {
          rel: "preload",
          href: e === "image" && l && l.imageSrcSet ? void 0 : t,
          as: e
        },
        l
      ), Fe.set(i, t), a.querySelector(n) !== null || e === "style" && a.querySelector(Bi(i)) || e === "script" && a.querySelector(Li(i))))) {
        var s = a.createElement("link");
        he(s, "link", t), e === "style" && (s[iu] = !0, s.onload = s.onerror = function() {
          Qr(s);
        }), le(s), a.head.appendChild(s);
      }
    }
  }
  function py(t, e) {
    Vl.m(t, e);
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
      if (!Fe.has(i) && (t = F({ rel: "modulepreload", href: t }, e), Fe.set(i, t), l.querySelector(n) === null)) {
        switch (a) {
          case "audioworklet":
          case "paintworklet":
          case "serviceworker":
          case "sharedworker":
          case "worker":
          case "script":
            if (l.querySelector(Li(i)))
              return;
        }
        a = l.createElement("link"), he(a, "link", t), le(a), l.head.appendChild(a);
      }
    }
  }
  function Sy(t, e, l) {
    Vl.S(t, e, l);
    var a = qn;
    if (a && t) {
      var n = en(a).hoistableStyles, i = Bn(t);
      e = e || "default";
      var s = n.get(i);
      if (!s) {
        var r = { loading: 0, preload: null };
        if (s = a.querySelector(
          Bi(i)
        ))
          r.loading = 5;
        else {
          t = F(
            { rel: "stylesheet", href: t, "data-precedence": e },
            l
          ), (l = Fe.get(i)) && lr(t, l);
          var g = s = a.createElement("link");
          le(g), he(g, "link", t), g._p = new Promise(function(T, A) {
            g.onload = T, g.onerror = A;
          }), g.addEventListener("load", function() {
            r.loading |= 1;
          }), g.addEventListener("error", function() {
            r.loading |= 2;
          }), r.loading |= 4, vs(s, e, a);
        }
        s = {
          type: "stylesheet",
          instance: s,
          count: 1,
          state: r
        }, n.set(i, s);
      }
    }
  }
  function by(t, e) {
    Vl.X(t, e);
    var l = qn;
    if (l && t) {
      var a = en(l).hoistableScripts, n = Ln(t), i = a.get(n);
      i || (i = l.querySelector(Li(n)), i || (t = F({ src: t, async: !0 }, e), (e = Fe.get(n)) && ar(t, e), i = l.createElement("script"), le(i), he(i, "link", t), l.head.appendChild(i)), i = {
        type: "script",
        instance: i,
        count: 1,
        state: null
      }, a.set(n, i));
    }
  }
  function _y(t, e) {
    Vl.M(t, e);
    var l = qn;
    if (l && t) {
      var a = en(l).hoistableScripts, n = Ln(t), i = a.get(n);
      i || (i = l.querySelector(Li(n)), i || (t = F({ src: t, async: !0, type: "module" }, e), (e = Fe.get(n)) && ar(t, e), i = l.createElement("script"), le(i), he(i, "link", t), l.head.appendChild(i)), i = {
        type: "script",
        instance: i,
        count: 1,
        state: null
      }, a.set(n, i));
    }
  }
  function Dm(t, e, l, a) {
    var n = (n = Ye.current) ? qi(n) : null;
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
          ).hoistableStyles, s = i.get(t);
          if (s || (n = n.ownerDocument || n, s = {
            type: "stylesheet",
            instance: null,
            count: 0,
            state: { loading: 0, preload: null }
          }, i.set(t, s), (i = n.querySelector(
            Bi(t)
          )) ? i._p || (s.instance = i, s.state.loading = 5) : (i = Fe.get(t), i || (i = {
            rel: "preload",
            as: "style",
            href: l.href,
            crossOrigin: l.crossOrigin,
            integrity: l.integrity,
            media: l.media,
            hrefLang: l.hrefLang,
            referrerPolicy: l.referrerPolicy
          }, Fe.set(t, i)), Ey(
            n,
            t,
            i,
            s.state
          ))), e && a === null)
            throw Error(u(528, ""));
          return s;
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
  function Bi(t) {
    return 'link[rel="stylesheet"][' + t + "]";
  }
  function Rm(t) {
    return F({}, t, {
      "data-precedence": t.precedence,
      precedence: null
    });
  }
  function Ey(t, e, l, a) {
    if (e = t.querySelector(
      'link[rel="preload"][as="style"][' + e + "]"
    )) {
      if (e[iu] !== !0) {
        a.loading = 1;
        return;
      }
    } else
      e = t.createElement("link"), e[iu] = !0, e.onload = e.onerror = Qr.bind(null, e), he(e, "link", l), le(e), t.head.appendChild(e);
    a.preload = e, e.addEventListener("load", function() {
      return a.loading |= 1;
    }), e.addEventListener("error", function() {
      return a.loading |= 2;
    });
  }
  function Ln(t) {
    return '[src="' + Qe(t) + '"]';
  }
  function Li(t) {
    return "script[async]" + t;
  }
  function Um(t, e, l) {
    if (e.count++, e.instance === null)
      switch (e.type) {
        case "style":
          var a = t.querySelector(
            'style[data-href~="' + Qe(l.href) + '"]'
          );
          if (a)
            return e.instance = a, le(a), a;
          var n = F({}, l, {
            "data-href": l.href,
            "data-precedence": l.precedence,
            href: null,
            precedence: null
          });
          return a = (t.ownerDocument || t).createElement(
            "style"
          ), le(a), he(a, "style", n), vs(a, l.precedence, t), e.instance = a;
        case "stylesheet":
          n = Bn(l.href);
          var i = t.querySelector(
            Bi(n)
          );
          if (i)
            return e.state.loading |= 4, e.instance = i, le(i), i;
          a = Rm(l), (n = Fe.get(n)) && lr(a, n), i = (t.ownerDocument || t).createElement("link"), le(i);
          var s = i;
          return s._p = new Promise(function(r, g) {
            s.onload = r, s.onerror = g;
          }), he(i, "link", a), e.state.loading |= 4, vs(i, l.precedence, t), e.instance = i;
        case "script":
          return i = Ln(l.src), (n = t.querySelector(
            Li(i)
          )) ? (e.instance = n, le(n), n) : (a = l, (n = Fe.get(i)) && (a = F({}, l), ar(a, n)), t = t.ownerDocument || t, n = t.createElement("script"), le(n), he(n, "link", a), t.head.appendChild(n), e.instance = n);
        case "void":
          return null;
        default:
          throw Error(u(443, e.type));
      }
    else
      e.type === "stylesheet" && (e.state.loading & 4) === 0 && (a = e.instance, e.state.loading |= 4, vs(a, l.precedence, t));
    return e.instance;
  }
  function vs(t, e, l) {
    for (var a = l.querySelectorAll(
      'link[rel="stylesheet"][data-precedence],style[data-precedence]'
    ), n = a.length ? a[a.length - 1] : null, i = n, s = 0; s < a.length; s++) {
      var r = a[s];
      if (r.dataset.precedence === e) i = r;
      else if (i !== n) break;
    }
    i ? i.parentNode.insertBefore(t, i.nextSibling) : (e = l.nodeType === 9 ? l.head : l, e.insertBefore(t, e.firstChild));
  }
  function lr(t, e) {
    t.crossOrigin == null && (t.crossOrigin = e.crossOrigin), t.referrerPolicy == null && (t.referrerPolicy = e.referrerPolicy), t.title == null && (t.title = e.title);
  }
  function ar(t, e) {
    t.crossOrigin == null && (t.crossOrigin = e.crossOrigin), t.referrerPolicy == null && (t.referrerPolicy = e.referrerPolicy), t.integrity == null && (t.integrity = e.integrity);
  }
  var ys = null;
  function Hm(t, e, l) {
    if (ys === null) {
      var a = /* @__PURE__ */ new Map(), n = ys = /* @__PURE__ */ new Map();
      n.set(l, a);
    } else
      n = ys, a = n.get(l), a || (a = /* @__PURE__ */ new Map(), n.set(l, a));
    if (a.has(t)) return a;
    for (a.set(t, null), l = l.getElementsByTagName(t), n = 0; n < l.length; n++) {
      var i = l[n];
      if (!(i[ti] || i[ce] || t === "link" && i.getAttribute("rel") === "stylesheet") && i.namespaceURI !== "http://www.w3.org/2000/svg") {
        var s = i.getAttribute(e) || "";
        s = t + s;
        var r = a.get(s);
        r ? r.push(i) : a.set(s, [i]);
      }
    }
    return a;
  }
  function nr(t, e, l) {
    t = t.ownerDocument || t, t.head.insertBefore(
      l,
      e === "title" ? t.querySelector("head > title") : null
    );
  }
  function xy(t, e, l) {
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
  function wm(t, e) {
    return t === "img" && e.src != null && e.src !== "" && e.onLoad == null && e.loading !== "lazy";
  }
  function qm(t) {
    return !(t.type === "stylesheet" && (t.state.loading & 3) === 0);
  }
  function Bm(t) {
    return (t.width || 100) * (t.height || 100) * (typeof devicePixelRatio == "number" ? devicePixelRatio : 1) * 0.25;
  }
  function Lm(t, e) {
    typeof e.decode == "function" && (t.imgCount++, e.complete || (t.imgBytes += Bm(e), t.suspenseyImages.push(e)), t = Oy.bind(t), e.decode().then(t, t));
  }
  function Ty(t, e, l, a) {
    if (l.type === "stylesheet" && (typeof a.media != "string" || matchMedia(a.media).matches !== !1) && (l.state.loading & 4) === 0) {
      if (l.instance === null) {
        var n = Bn(a.href), i = e.querySelector(
          Bi(n)
        );
        if (i) {
          e = i._p, e !== null && typeof e == "object" && typeof e.then == "function" && (t.count++, t = Gi.bind(t), e.then(t, t)), l.state.loading |= 4, l.instance = i, le(i);
          return;
        }
        i = e.ownerDocument || e, a = Rm(a), (n = Fe.get(n)) && lr(a, n), i = i.createElement("link"), le(i);
        var s = i;
        s._p = new Promise(function(r, g) {
          s.onload = r, s.onerror = g;
        }), he(i, "link", a), l.instance = i;
      }
      t.stylesheets === null && (t.stylesheets = /* @__PURE__ */ new Map()), t.stylesheets.set(l, e), (e = l.state.preload) && (l.state.loading & 3) === 0 && (t.count++, l = Gi.bind(t), e.addEventListener("load", l), e.addEventListener("error", l));
    }
  }
  var ps = 0;
  function zy(t, e) {
    return t.stylesheets && t.count === 0 && bs(t, t.stylesheets), 0 < t.count || 0 < t.imgCount ? function(l) {
      var a = setTimeout(function() {
        if (t.stylesheets && bs(t, t.stylesheets), t.unsuspend) {
          var i = t.unsuspend;
          t.unsuspend = null, i();
        }
      }, 6e4 + e);
      0 < t.imgBytes && ps === 0 && (ps = 62500 * Qv());
      var n = setTimeout(
        function() {
          if (t.waitingForImages = !1, t.count === 0 && (t.stylesheets && bs(t, t.stylesheets), t.unsuspend)) {
            var i = t.unsuspend;
            t.unsuspend = null, i();
          }
        },
        (t.imgBytes > ps ? 50 : 800) + e
      );
      return t.unsuspend = l, function() {
        t.unsuspend = null, clearTimeout(a), clearTimeout(n);
      };
    } : null;
  }
  function Gm(t) {
    if (t.count === 0 && (t.imgCount === 0 || !t.waitingForImages)) {
      if (t.stylesheets) bs(t, t.stylesheets);
      else if (t.unsuspend) {
        var e = t.unsuspend;
        t.unsuspend = null, e();
      }
    }
  }
  function Gi() {
    this.count--, Gm(this);
  }
  function Oy() {
    this.imgCount--, Gm(this);
  }
  var Ss = null;
  function bs(t, e) {
    t.stylesheets = null, t.unsuspend !== null && (t.count++, Ss = /* @__PURE__ */ new Map(), e.forEach(Ny, t), Ss = null, Gi.call(t));
  }
  function Ny(t, e) {
    if (!(e.state.loading & 4)) {
      var l = Ss.get(t);
      if (l) var a = l.get(null);
      else {
        l = /* @__PURE__ */ new Map(), Ss.set(t, l);
        for (var n = t.querySelectorAll(
          "link[data-precedence],style[data-precedence]"
        ), i = 0; i < n.length; i++) {
          var s = n[i];
          (s.nodeName === "LINK" || s.getAttribute("media") !== "not all") && (l.set(s.dataset.precedence, s), a = s);
        }
        a && l.set(null, a);
      }
      n = e.instance, s = n.getAttribute("data-precedence"), i = l.get(s) || a, i === a && l.set(null, n), l.set(s, n), this.count++, a = Gi.bind(this), n.addEventListener("load", a), n.addEventListener("error", a), i ? i.parentNode.insertBefore(n, i.nextSibling) : (t = t.nodeType === 9 ? t.head : t, t.insertBefore(n, t.firstChild)), e.state.loading |= 4;
    }
  }
  var Gn = {
    $$typeof: et,
    Provider: null,
    Consumer: null,
    _currentValue: Pe,
    _currentValue2: Pe,
    _threadCount: 0
  };
  function jy(t, e, l, a, n, i, s, r, g) {
    this.tag = 1, this.containerInfo = t, this.pingCache = this.current = this.pendingChildren = null, this.timeoutHandle = -1, this.callbackNode = this.next = this.pendingContext = this.context = this.cancelPendingCommit = null, this.callbackPriority = 0, this.expirationTimes = ll(-1), this.entangledLanes = this.shellSuspendCounter = this.errorRecoveryDisabledLanes = this.expiredLanes = this.warmLanes = this.pingedLanes = this.suspendedLanes = this.pendingLanes = 0, this.entanglements = ll(0), this.hiddenUpdates = ll(null), this.identifierPrefix = a, this.onUncaughtError = n, this.onCaughtError = i, this.onRecoverableError = s, this.pooledCache = null, this.pooledCacheLanes = 0, this.formState = g, this.transitionTypes = null, this.incompleteTransitions = /* @__PURE__ */ new Map();
  }
  function Ym(t, e, l, a, n, i, s, r, g, T, A, w) {
    return t = new jy(
      t,
      e,
      l,
      s,
      g,
      T,
      A,
      w,
      r
    ), e = 1, i === !0 && (e |= 24), i = Te(3, null, null, e), t.current = i, i.stateNode = t, e = pc(), e.refCount++, t.pooledCache = e, e.refCount++, i.memoizedState = {
      element: a,
      isDehydrated: l,
      cache: e
    }, Ec(i), t;
  }
  function Vm(t) {
    return t ? (t = dn, t) : dn;
  }
  function Qm(t, e, l, a, n, i) {
    n = Vm(n), a.context === null ? a.context = n : a.pendingContext = n, a = aa(e), a.payload = { element: l }, i = i === void 0 ? null : i, i !== null && (a.callback = i), l = na(t, a, e), l !== null && (je(l, t, e), yi(l, t, e));
  }
  function Xm(t, e) {
    if (t = t.memoizedState, t !== null && t.dehydrated !== null) {
      var l = t.retryLane;
      t.retryLane = l !== 0 && l < e ? l : e;
    }
  }
  function ir(t, e) {
    Xm(t, e), (t = t.alternate) && Xm(t, e);
  }
  function Zm(t) {
    if (t.tag === 13 || t.tag === 31) {
      var e = Ma(t, 67108864);
      e !== null && je(e, t, 67108864), ir(t, 67108864);
    }
  }
  function Km(t) {
    if (t.tag === 13 || t.tag === 31) {
      var e = qe();
      e = Bs(e);
      var l = Ma(t, e);
      l !== null && je(l, t, e), ir(t, e);
    }
  }
  var Yn = !0;
  function Ay(t, e, l, a) {
    var n = P.T;
    P.T = null;
    var i = ot.p;
    try {
      ot.p = 2, ur(t, e, l, a);
    } finally {
      ot.p = i, P.T = n;
    }
  }
  function My(t, e, l, a) {
    var n = P.T;
    P.T = null;
    var i = ot.p;
    try {
      ot.p = 8, ur(t, e, l, a);
    } finally {
      ot.p = i, P.T = n;
    }
  }
  function ur(t, e, l, a) {
    if (Yn) {
      var n = sr(a);
      if (n === null)
        Yo(
          t,
          e,
          a,
          _s,
          l
        ), km(t, a);
      else if (Dy(
        n,
        t,
        e,
        l,
        a
      ))
        a.stopPropagation();
      else if (km(t, a), e & 4 && -1 < Cy.indexOf(t)) {
        for (; n !== null; ) {
          var i = tn(n);
          if (i !== null)
            switch (i.tag) {
              case 3:
                if (i = i.stateNode, i.current.memoizedState.isDehydrated) {
                  var s = rl(i.pendingLanes);
                  if (s !== 0) {
                    var r = i;
                    for (r.pendingLanes |= 2, r.entangledLanes |= 2; s; ) {
                      var g = 1 << 31 - Pt(s);
                      r.entanglements[1] |= g, s &= ~g;
                    }
                    El(i), (At & 6) === 0 && (us = ve() + 500, Ri(0));
                  }
                }
                break;
              case 31:
              case 13:
                r = Ma(i, 2), r !== null && je(r, i, 2), os(), ir(i, 2);
            }
          if (i = sr(a), i === null && Yo(
            t,
            e,
            a,
            _s,
            l
          ), i === n) break;
          n = i;
        }
        n !== null && a.stopPropagation();
      } else
        Yo(
          t,
          e,
          a,
          null,
          l
        );
    }
  }
  function sr(t) {
    return t = Zs(t), cr(t);
  }
  var _s = null;
  function cr(t) {
    if (_s = null, t = Oa(t), t !== null) {
      var e = m(t);
      if (e === null) t = null;
      else {
        var l = e.tag;
        if (l === 13) {
          if (t = v(e), t !== null) return t;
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
    return _s = t, null;
  }
  function Jm(t) {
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
        switch (Us()) {
          case eu:
            return 2;
          case lu:
            return 8;
          case Ea:
          case Hs:
            return 32;
          case au:
            return 268435456;
          default:
            return 32;
        }
      default:
        return 32;
    }
  }
  var or = !1, va = null, ya = null, pa = null, Yi = /* @__PURE__ */ new Map(), Vi = /* @__PURE__ */ new Map(), Sa = [], Cy = "mousedown mouseup touchcancel touchend touchstart auxclick dblclick pointercancel pointerdown pointerup dragend dragstart drop compositionend compositionstart keydown keypress keyup input textInput copy cut paste click change contextmenu reset".split(
    " "
  );
  function km(t, e) {
    switch (t) {
      case "focusin":
      case "focusout":
        va = null;
        break;
      case "dragenter":
      case "dragleave":
        ya = null;
        break;
      case "mouseover":
      case "mouseout":
        pa = null;
        break;
      case "pointerover":
      case "pointerout":
        Yi.delete(e.pointerId);
        break;
      case "gotpointercapture":
      case "lostpointercapture":
        Vi.delete(e.pointerId);
    }
  }
  function Qi(t, e, l, a, n, i) {
    return t === null || t.nativeEvent !== i ? (t = {
      blockedOn: e,
      domEventName: l,
      eventSystemFlags: a,
      nativeEvent: i,
      targetContainers: [n]
    }, e !== null && (e = tn(e), e !== null && Zm(e)), t) : (t.eventSystemFlags |= a, e = t.targetContainers, n !== null && e.indexOf(n) === -1 && e.push(n), t);
  }
  function Dy(t, e, l, a, n) {
    switch (e) {
      case "focusin":
        return va = Qi(
          va,
          t,
          e,
          l,
          a,
          n
        ), !0;
      case "dragenter":
        return ya = Qi(
          ya,
          t,
          e,
          l,
          a,
          n
        ), !0;
      case "mouseover":
        return pa = Qi(
          pa,
          t,
          e,
          l,
          a,
          n
        ), !0;
      case "pointerover":
        var i = n.pointerId;
        return Yi.set(
          i,
          Qi(
            Yi.get(i) || null,
            t,
            e,
            l,
            a,
            n
          )
        ), !0;
      case "gotpointercapture":
        return i = n.pointerId, Vi.set(
          i,
          Qi(
            Vi.get(i) || null,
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
  function Im(t) {
    var e = Oa(t.target);
    if (e !== null) {
      var l = m(e);
      if (l !== null) {
        if (e = l.tag, e === 13) {
          if (e = v(l), e !== null) {
            t.blockedOn = e, Gr(t.priority, function() {
              Km(l);
            });
            return;
          }
        } else if (e === 31) {
          if (e = _(l), e !== null) {
            t.blockedOn = e, Gr(t.priority, function() {
              Km(l);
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
  function Es(t) {
    if (t.blockedOn !== null) return !1;
    for (var e = t.targetContainers; 0 < e.length; ) {
      var l = sr(t.nativeEvent);
      if (l === null) {
        l = t.nativeEvent;
        var a = new l.constructor(
          l.type,
          l
        );
        Xs = a, l.target.dispatchEvent(a), Xs = null;
      } else
        return e = tn(l), e !== null && Zm(e), t.blockedOn = l, !1;
      e.shift();
    }
    return !0;
  }
  function Wm(t, e, l) {
    Es(t) && l.delete(e);
  }
  function Ry() {
    or = !1, va !== null && Es(va) && (va = null), ya !== null && Es(ya) && (ya = null), pa !== null && Es(pa) && (pa = null), Yi.forEach(Wm), Vi.forEach(Wm);
  }
  function xs(t, e) {
    t.blockedOn === e && (t.blockedOn = null, or || (or = !0, o.unstable_scheduleCallback(
      o.unstable_NormalPriority,
      Ry
    )));
  }
  var Ts = null;
  function Fm(t) {
    Ts !== t && (Ts = t, o.unstable_scheduleCallback(
      o.unstable_NormalPriority,
      function() {
        Ts === t && (Ts = null);
        for (var e = 0; e < t.length; e += 3) {
          var l = t[e], a = t[e + 1], n = t[e + 2];
          if (typeof a != "function") {
            if (cr(a || l) === null)
              continue;
            break;
          }
          var i = tn(l);
          i !== null && (t.splice(e, 3), e -= 3, Qc(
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
    function e(g) {
      return xs(g, t);
    }
    va !== null && xs(va, t), ya !== null && xs(ya, t), pa !== null && xs(pa, t), Yi.forEach(e), Vi.forEach(e);
    for (var l = 0; l < Sa.length; l++) {
      var a = Sa[l];
      a.blockedOn === t && (a.blockedOn = null);
    }
    for (; 0 < Sa.length && (l = Sa[0], l.blockedOn === null); )
      Im(l), l.blockedOn === null && Sa.shift();
    if (l = (t.ownerDocument || t).$$reactFormReplay, l != null)
      for (a = 0; a < l.length; a += 3) {
        var n = l[a], i = l[a + 1], s = n[xe] || null;
        if (typeof i == "function")
          s || Fm(l);
        else if (s) {
          var r = null;
          if (i && i.hasAttribute("formAction")) {
            if (n = i, s = i[xe] || null)
              r = s.formAction;
            else if (cr(n) !== null) continue;
          } else r = s.action;
          typeof r == "function" ? l[a + 1] = r : (l.splice(a, 3), a -= 3), Fm(l);
        }
      }
  }
  function $m() {
    function t(i) {
      i.canIntercept && i.info === "react-transition" && i.intercept({
        handler: function() {
          return new Promise(function(s) {
            return n = s;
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
  function rr(t) {
    this._internalRoot = t;
  }
  zs.prototype.render = rr.prototype.render = function(t) {
    var e = this._internalRoot;
    if (e === null) throw Error(u(409));
    var l = e.current, a = qe();
    Qm(l, a, t, e, null, null);
  }, zs.prototype.unmount = rr.prototype.unmount = function() {
    var t = this._internalRoot;
    if (t !== null) {
      this._internalRoot = null;
      var e = t.containerInfo;
      Qm(t.current, 2, null, t, null, null), os(), e[Pa] = null;
    }
  };
  function zs(t) {
    this._internalRoot = t;
  }
  zs.prototype.unstable_scheduleHydration = function(t) {
    if (t) {
      var e = Lr();
      t = { blockedOn: null, target: t, priority: e };
      for (var l = 0; l < Sa.length && e !== 0 && e < Sa[l].priority; l++) ;
      Sa.splice(l, 0, t), l === 0 && Im(t);
    }
  };
  var Pm = h.version;
  if (Pm !== "19.3.1")
    throw Error(
      u(
        527,
        Pm,
        "19.3.1"
      )
    );
  ot.findDOMNode = function(t) {
    var e = t._reactInternals;
    if (e === void 0)
      throw typeof t.render == "function" ? Error(u(188)) : (t = Object.keys(t).join(","), Error(u(268, t)));
    return t = C(e), t = t !== null ? z(t) : null, t = t === null ? null : t.stateNode, t;
  };
  var Uy = {
    bundleType: 0,
    version: "19.3.1",
    rendererPackageName: "react-dom",
    currentDispatcherRef: P,
    reconcilerVersion: "19.3.1"
  };
  if (typeof __REACT_DEVTOOLS_GLOBAL_HOOK__ < "u") {
    var Os = __REACT_DEVTOOLS_GLOBAL_HOOK__;
    if (!Os.isDisabled && Os.supportsFiber)
      try {
        Ol = Os.inject(
          Uy
        ), se = Os;
      } catch {
      }
  }
  return Zi.createRoot = function(t, e) {
    if (!d(t)) throw Error(u(299));
    var l = !1, a = "", n = Vd, i = Qd, s = Xd;
    return e != null && (e.unstable_strictMode === !0 && (l = !0), e.identifierPrefix !== void 0 && (a = e.identifierPrefix), e.onUncaughtError !== void 0 && (n = e.onUncaughtError), e.onCaughtError !== void 0 && (i = e.onCaughtError), e.onRecoverableError !== void 0 && (s = e.onRecoverableError)), e = Ym(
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
      s,
      $m
    ), t[Pa] = e.current, Go(t), new rr(e);
  }, Zi.hydrateRoot = function(t, e, l) {
    if (!d(t)) throw Error(u(299));
    var a = !1, n = "", i = Vd, s = Qd, r = Xd, g = null;
    return l != null && (l.unstable_strictMode === !0 && (a = !0), l.identifierPrefix !== void 0 && (n = l.identifierPrefix), l.onUncaughtError !== void 0 && (i = l.onUncaughtError), l.onCaughtError !== void 0 && (s = l.onCaughtError), l.onRecoverableError !== void 0 && (r = l.onRecoverableError), l.formState !== void 0 && (g = l.formState)), e = Ym(
      t,
      1,
      !0,
      e,
      l ?? null,
      a,
      n,
      g,
      i,
      s,
      r,
      $m
    ), e.context = Vm(null), l = e.current, a = qe(), a = Bs(a), n = aa(a), n.callback = null, na(l, n, a), l = a, e.current.lanes = l, fl(e, l), El(e), t[Pa] = e.current, Go(t), new zs(e);
  }, Zi.version = "19.3.1", Zi;
}
var og;
function Xy() {
  if (og) return dr.exports;
  og = 1;
  function o() {
    if (!(typeof __REACT_DEVTOOLS_GLOBAL_HOOK__ > "u" || typeof __REACT_DEVTOOLS_GLOBAL_HOOK__.checkDCE != "function"))
      try {
        __REACT_DEVTOOLS_GLOBAL_HOOK__.checkDCE(o);
      } catch (h) {
        console.error(h);
      }
  }
  return o(), dr.exports = Qy(), dr.exports;
}
var Zy = Xy(), X = Mr();
const yr = /* @__PURE__ */ wy(X);
var Ky = Ag();
function Jy(o) {
  return typeof o == "object" ? o.key : o;
}
function ky(o, h) {
  const c = o.length;
  return new Proxy(o, {
    get(u, d, m) {
      if (typeof d == "string") {
        const v = d.charCodeAt(0);
        if (v >= 48 && v <= 57) {
          const _ = +d;
          if (Number.isInteger(_) && _ >= 0 && _ < c) {
            let O = u[_];
            if (typeof O != "object") {
              const C = h[_ * 2];
              O = u[_] = {
                index: _,
                key: O,
                start: C,
                size: h[_ * 2 + 1],
                end: C + h[_ * 2 + 1],
                lane: 0
              };
            }
            return O;
          }
        }
        if (d === "length") return c;
      }
      return Reflect.get(u, d, m);
    }
  });
}
function Qn(o, h, c) {
  let u = c.initialDeps ?? [], d, m = !0;
  function v() {
    const _ = o();
    return (_.length !== u.length || _.some((C, z) => u[z] !== C)) && (u = _, d = h(..._), c != null && c.onChange && !(m && c.skipInitialOnChange) && c.onChange(d), m = !1), d;
  }
  return v.updateDeps = (_) => {
    u = _;
  }, v;
}
function rg(o, h) {
  if (o === void 0)
    throw new Error("Unexpected undefined");
  return o;
}
const _a = (o, h) => Math.abs(o - h) < 1.01, Iy = (o, h, c) => {
  let u;
  return Object.assign(
    function(...d) {
      o.clearTimeout(u), u = o.setTimeout(() => h.apply(this, d), c);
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
  elementMax: c,
  holdOffset: u,
  scrollOffset: d,
  pendingWrite: m,
  clampedMaxAtWrite: v,
  ownWriteAt: _
}) {
  var O;
  return h && m === null && o === d ? "spurious" : m !== null && Math.abs(o - m.target) < 1.5 ? "readBack" : m !== null && !m.smooth && c !== null && m.target > c + u + 0.5 && Math.abs(o - (c + u)) < 1.5 || m !== null && !m.smooth && ((O = m.lowMaxes) != null && O.some((C) => Math.abs(o - C) < 1.5)) ? "clampedReadBack" : v !== null && Math.abs(o - v) < 1.5 ? "clampedEcho" : !h && _ !== null && Math.abs(o - _) < 1.5 ? "restEcho" : "external";
}
const Fy = (o) => o === "smooth" || o === "smoothFinishing";
function $y({
  kind: o,
  offset: h,
  command: c,
  target: u
}) {
  let d;
  const m = () => d ?? (d = u());
  return o !== "spurious" && o !== "readBack" && // Our own write, clamped (`clampedReadBack`, #1310): the command is not
  // retired by it, and reconcile retargets below the new max.
  o !== "clampedReadBack" && (c == null ? void 0 : c.index) != null && // Nothing has been written for a command waiting for the tail; these
  // are the fling's events.
  c.phase !== "queued" && // A non-smooth write lands at once, so any other scroll event is the
  // user's, even before reconcile saw the target reached (the target may
  // keep moving, or iOS ignored the write under a finger). A write the
  // browser clamped because the sizer hasn't grown yet reads back at the
  // max, which is also where the fresh target clamps, so the check below
  // keeps it reconciling (#1294). While a smooth scroll's animation may
  // still report, its events look like a user's, so it yields only once it
  // has landed.
  !Fy(c.phase) && !_a(h, c.lastTargetOffset) && !_a(h, m()) && // Our own write reported again at rest (`restEcho`): nothing else has
  // moved the element, but reconcile writes only a target that moved. Once
  // the target has moved since the command wrote it, reconcile lands the
  // command there (with `scrollend`, a correction's echo arrives before
  // reconcile has run on the measurements behind it); while it has not,
  // nothing will bring the element back, and the command ends here.
  (o !== "restEcho" || m() === c.lastTargetOffset) && // A compensation write's clamped echo (#1258) keeps the command. The
  // order is deliberate, not tidiness: this clause stays after `target()`
  // (and `clampedReadBack` before it) because `target()` can rebuild the
  // measurements, so it must run for exactly the events it always did.
  o !== "clampedEcho";
}
const xr = 40;
function Py(o) {
  const h = o[o.length - 1];
  if (h === void 0) return !1;
  let c = o.length - 2;
  for (; c >= 0 && h.t - o[c].t < xr; ) c--;
  if (c < 0) return !1;
  const u = o[c];
  let d = c - 1;
  for (; d >= 0 && u.t - o[d].t < xr; ) d--;
  if (d < 0) return !1;
  const m = o[d], v = (h.offset - u.offset) / (h.t - u.t), _ = (u.offset - m.offset) / (u.t - m.t);
  return v * _ >= 0 && Math.abs(v) >= 2 * Math.abs(_) && Math.abs(v) - Math.abs(_) >= 0.8;
}
function t1(o) {
  const h = o[o.length - 1];
  if (h === void 0) return !1;
  let c = o.length - 2;
  for (; c >= 0 && h.t - o[c].t < xr; ) c--;
  if (c < 0) return !1;
  const u = o[c];
  return Math.abs(h.offset - u.offset) / (h.t - u.t) >= 0.05;
}
let Ki;
const Ms = () => {
  if (Ki !== void 0) return Ki;
  if (typeof navigator > "u") return Ki = !1;
  if (/iP(hone|od|ad)/.test(navigator.userAgent)) return Ki = !0;
  const o = navigator.maxTouchPoints;
  return Ki = navigator.platform === "MacIntel" && o !== void 0 && o > 0;
};
let pr;
const e1 = () => pr !== void 0 ? pr : pr = Ms() && typeof CSS < "u" && typeof CSS.supports == "function" && CSS.supports("overflow-anchor: auto"), l1 = () => !Ms() || e1();
let Ns;
const a1 = () => {
  if (Ns !== void 0) return Ns;
  if (typeof navigator > "u") return Ns = !1;
  const o = navigator.userAgent;
  return Ns = /AppleWebKit/.test(o) && !/Chrome|Chromium|Android|jsdom|HappyDOM/.test(o);
}, Xn = {
  capture: !0,
  passive: !0
};
class n1 {
  constructor(h) {
    this.host = h, this._touch = null, this.inMotion = () => this._touch !== null && this._touch.phase !== "lateFling", this.dragging = () => {
      var c;
      return ((c = this._touch) == null ? void 0 : c.phase) === "down" && this._touch.moved;
    }, this.tail = () => {
      var c;
      return ((c = this._touch) == null ? void 0 : c.phase) === "tail" ? this._touch.moved ? "fling" : "tap" : null;
    }, this.onScroll = ({
      isScrolling: c,
      ownReadBack: u,
      moved: d,
      external: m
    }) => {
      var v, _, O;
      return c && ((v = this._touch) == null ? void 0 : v.phase) === "tail" ? this._openTail(this._touch.moved || !u, !1) : ((_ = this._touch) == null ? void 0 : _.phase) === "lateFling" && (this.host.now() > this._touch.until ? this._touch = null : m && c && d && this._openTail(!0, !1)), !u && c && d && ((O = this._touch) == null ? void 0 : O.phase) === "down" ? (this._touch.moved = !0, !0) : !1;
    }, this.touchStart = () => {
      this.end(), this._touch = { phase: "down", moved: !1 };
    }, this.touchEnd = () => {
      var c;
      const u = ((c = this._touch) == null ? void 0 : c.phase) === "down" && this._touch.moved;
      this.end(), this._openTail(u, u);
    }, this.end = () => {
      var c;
      const u = this.host.getWindow();
      ((c = this._touch) == null ? void 0 : c.phase) === "tail" && u != null && u.clearTimeout(this._touch.timerId), this._touch = null;
    }, this.listen = (c) => {
      const u = () => this.touchStart(), d = () => this.touchEnd();
      return c.addEventListener("touchstart", u, Xn), c.addEventListener("touchend", d, Xn), c.addEventListener("touchcancel", d, Xn), () => {
        c.removeEventListener(
          "touchstart",
          u,
          Xn
        ), c.removeEventListener("touchend", d, Xn), c.removeEventListener(
          "touchcancel",
          d,
          Xn
        ), this.end();
      };
    }, this._openTail = (c, u) => {
      const d = this.host.getWindow();
      if (d == null) return;
      this.end();
      const m = {
        phase: "tail",
        moved: c,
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
const fg = (o) => {
  const { clientWidth: h, clientHeight: c } = o;
  return { width: h, height: c };
}, Mg = (o) => {
  const h = /* @__PURE__ */ new Set();
  return {
    schedule: (c) => {
      const u = o.requestAnimationFrame(() => {
        h.delete(u), c();
      });
      h.add(u);
    },
    cancel: () => {
      h.forEach((c) => o.cancelAnimationFrame(c)), h.clear();
    }
  };
}, i1 = (o) => o, u1 = (o) => {
  const h = o.overscan * Math.max(o.lanes ?? 1, 1), c = Math.max(o.startIndex - h, 0), d = Math.min(o.endIndex + h, o.count - 1) - c + 1, m = new Array(d);
  for (let v = 0; v < d; v++)
    m[v] = c + v;
  return m;
}, s1 = (o, h) => {
  const c = o.scrollElement;
  if (!c)
    return;
  const u = o.targetWindow;
  if (!u)
    return;
  const d = (_) => {
    const { width: O, height: C } = _;
    h({ width: Math.round(O), height: Math.round(C) });
  };
  if (d(fg(c)), !u.ResizeObserver)
    return () => {
    };
  const m = Mg(u), v = new u.ResizeObserver(() => {
    const _ = () => {
      d(fg(c));
    };
    o.options.useAnimationFrameWithResizeObserver ? m.schedule(_) : _();
  });
  return v.observe(c, { box: "content-box" }), () => {
    v.unobserve(c), m.cancel();
  };
}, Tr = {
  passive: !0
}, c1 = typeof window > "u" ? !0 : "onscrollend" in window, o1 = (o, h, c) => {
  const u = o.scrollElement;
  if (!u)
    return;
  const d = o.targetWindow;
  if (!d)
    return;
  const m = o.options.useScrollendEvent && c1;
  let v = 0;
  const _ = m ? null : Iy(
    d,
    () => h(c(u), !1),
    o.options.isScrollingResetDelay
  ), O = (p) => () => {
    v = c(u), _ == null || _(), h(v, p);
  }, C = O(!0), z = O(!1);
  return u.addEventListener("scroll", C, Tr), m && u.addEventListener("scrollend", z, Tr), () => {
    u.removeEventListener("scroll", C), m && u.removeEventListener("scrollend", z), _ == null || _.cancel();
  };
}, r1 = (o, h) => o1(o, h, (c) => {
  const { horizontal: u, isRtl: d } = o.options;
  return u ? c.scrollLeft * (d && -1 || 1) : c.scrollTop;
}), f1 = (o, h, c) => {
  if (c.options.useCachedMeasurements) {
    const u = c.indexFromElement(o), d = c.options.getItemKey(u);
    return c.itemSizeCache.get(d) ?? c.options.estimateSize(u);
  }
  if (h != null && h.borderBoxSize) {
    const u = h.borderBoxSize[0];
    if (u)
      return Math.round(
        u[c.options.horizontal ? "inlineSize" : "blockSize"]
      );
  }
  if (!h) {
    const u = c.indexFromElement(o), d = c.options.getItemKey(u), m = c.itemSizeCache.get(d);
    if (m !== void 0)
      return m;
  }
  return o[c.options.horizontal ? "offsetWidth" : "offsetHeight"];
}, d1 = (o, {
  adjustments: h = 0,
  behavior: c
}, u) => {
  var d;
  const { scrollElement: m, options: v } = u, _ = o + h, O = v.horizontal && v.isRtl;
  (d = m == null ? void 0 : m.scrollTo) == null || d.call(m, {
    [v.horizontal ? "left" : "top"]: O ? -_ : _,
    behavior: c
  });
}, h1 = d1, dg = (o, h) => o === "smooth" ? h ? "smoothLanded" : "smooth" : "instant", Ji = (o) => (o == null ? void 0 : o.phase) === "smooth" || (o == null ? void 0 : o.phase) === "smoothLanded";
function m1(o, h, c, u) {
  if (h === 0) return !1;
  const d = u(0), m = /* @__PURE__ */ new Set();
  let v = 0;
  for (; v < o; ) {
    const O = c(v);
    if (O === d) break;
    m.add(O), v++;
  }
  const _ = o - v;
  if (_ === 0 || _ >= h) return !1;
  for (let O = 0; O < _; O++)
    if (u(O) !== c(v + O)) return !1;
  for (let O = _; O < h; O++)
    if (m.has(u(O))) return !1;
  return !0;
}
class g1 {
  constructor(h) {
    this.unsubs = [], this.scrollElement = null, this.targetWindow = null, this.isScrolling = !1, this._scrollState = null, this.measurementsCache = [], this._singleLaneMeasurements = null, this.itemSizeCache = /* @__PURE__ */ new Map(), this.elementKeys = /* @__PURE__ */ new WeakMap(), this.itemSizeCacheVersion = 0, this.builtMeasurementOptions = null, this.builtItemSizeCacheVersion = -1, this.pendingResizes = [], this.laneAssignments = /* @__PURE__ */ new Map(), this.pendingMin = null, this.prevLanes = void 0, this.lanesChangedFlag = !1, this.lanesSettling = !1, this.initialMeasurementsCacheApplied = !1, this.pendingScrollAnchor = null, this.scrollRect = null, this.scrollOffset = null, this.scrollDirection = null, this._holdOffset = 0, this._wheelTimer = null, this._edgeFlushFrame = null, this._reportedOverscroll = !1, this._trailing = 0, this._drawnListEnd = 1 / 0, this._iosGesture = new n1({
      getWindow: () => this.targetWindow,
      now: () => this.now(),
      // The end of a fling can move less than a pixel per scroll event, so
      // events can stop for 150ms while the fling is still running (seen on
      // an iPhone, 27.0.1). A command waiting for it would then be written
      // into the fling and overridden. The element having moved since the
      // last event means it has not ended: wait again. Not while our own
      // write has yet to report: that moved it.
      tailStillMoving: () => {
        const c = this.scrollState;
        if ((c == null ? void 0 : c.phase) !== "queued" || this.pendingWrite !== null)
          return !1;
        const u = this._readElementOffset();
        return u === null || this._lastElementOffset === null || Math.abs(u - this._lastElementOffset) < 1 ? !1 : (this._lastElementOffset = u, c.samples = [...c.samples ?? [], { t: this.now(), offset: u }], !0);
      },
      onTailClosed: () => {
        const c = this.scrollState;
        (c == null ? void 0 : c.phase) === "queued" && t1(c.samples ?? []) && (this.scrollState = null), this._flushHoldIfReady(!0), this._writeAwaitingCommand(), this._retryClampedAdjustment();
      }
    }), this._lastElementOffset = null, this.pendingWrite = null, this._ownWriteAt = null, this._clampedAdjustment = null, this.elementsCache = /* @__PURE__ */ new Map(), this._resizeBatch = null, this._dropQueued = !1, this._remountedNodes = /* @__PURE__ */ new WeakSet(), this._measuringRemount = !1, this.now = () => {
      var c, u, d;
      return ((d = (u = (c = this.targetWindow) == null ? void 0 : c.performance) == null ? void 0 : u.now) == null ? void 0 : d.call(u)) ?? Date.now();
    }, this.observer = /* @__PURE__ */ (() => {
      let c = null, u = null, d = !1, m = !1;
      const v = /* @__PURE__ */ new Set(), _ = () => {
        if (c)
          return c;
        const C = this.targetWindow;
        if (!C || !C.ResizeObserver)
          return null;
        const z = u = Mg(C);
        return c = new C.ResizeObserver((p) => {
          const D = () => {
            const Y = { sync: !1 };
            this._resizeBatch = Y;
            try {
              p.forEach(O);
            } finally {
              this._resizeBatch = null, Y.notify && (this.notify(Y.sync), this._noteClampMax(), this._flushHoldIfReady(!0), this._retryClampedAdjustment(), this.measureElement(null));
            }
          };
          if (this.options.useAnimationFrameWithResizeObserver)
            z.schedule(D);
          else {
            d = !0;
            try {
              D();
            } finally {
              d = !1;
            }
          }
        });
      }, O = (C) => {
        const z = C.target, p = this.indexFromElement(z);
        if (!z.isConnected) {
          this.observer.unobserve(z);
          for (const [Y, q] of this.elementsCache)
            if (q === z) {
              this.elementsCache.delete(Y);
              break;
            }
          return;
        }
        if (!this.isIndexInRange(p)) return;
        const D = this._remountedNodes.delete(z);
        if (this.shouldMeasureDuringScroll(p)) {
          this._measuringRemount = D;
          try {
            this.resizeItem(p, this.options.measureElement(z, C, this));
          } finally {
            this._measuringRemount = !1;
          }
        }
      };
      return {
        disconnect: () => {
          var C;
          (C = _()) == null || C.disconnect(), u == null || u.cancel(), v.clear(), m = !1, c = null, u = null;
        },
        observe: (C) => {
          const z = _();
          if (z) {
            if (!d) {
              z.observe(C, { box: "border-box" });
              return;
            }
            v.add(C), m || (m = !0, u == null || u.schedule(() => {
              m = !1, v.forEach((p) => {
                p.isConnected && (c == null || c.observe(p, { box: "border-box" }));
              }), v.clear();
            }));
          }
        },
        unobserve: (C) => {
          var z;
          v.delete(C), (z = _()) == null || z.unobserve(C);
        },
        isDelivering: () => d,
        asDelivery: (C) => {
          const z = d;
          d = !0;
          try {
            C();
          } finally {
            d = z;
          }
        }
      };
    })(), this.range = null, this.setOptions = (c) => {
      var u;
      const d = {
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
      for (const z in c) {
        const p = c[z];
        p !== void 0 && (d[z] = p);
      }
      const m = this.options;
      let v = null, _ = null, O = !1;
      if (m !== void 0 && m.enabled && d.enabled && d.anchorTo === "end" && this.scrollElement !== null) {
        const z = m.count, p = d.count, D = this.getMeasurements(), Y = ((u = this._singleLaneMeasurements) == null ? void 0 : u.items) ?? D, q = (U) => Jy(Y[U]), B = z > 0 ? q(0) : null, R = z > 0 ? q(z - 1) : null, M = p !== z || z > 0 && p > 0 && (d.getItemKey(0) !== B || d.getItemKey(p - 1) !== R), Q = d.paddingStart !== m.paddingStart;
        if (M || Q) {
          O = M;
          const U = z > 0 ? this.getVirtualItemForOffset(this.getScrollOffset()) ?? D[0] : null;
          U && (v = [U.key, this.getScrollOffset() - U.start]);
          const k = d.followOnAppend === !0 ? "auto" : d.followOnAppend || null;
          k && p > 0 && this.isAtEnd(m.scrollEndThreshold) && (z === 0 || d.getItemKey(p - 1) !== R) && (p > z || m1(
            z,
            p,
            q,
            d.getItemKey
          )) && (_ = k);
        }
      }
      this.options = d, O && (this.pendingMin = 0, this.itemSizeCacheVersion++);
      let C = null;
      if (v && this.scrollOffset !== null && !this._awaitingCommandReadBack()) {
        const [z, p] = v, D = this.getMeasurements(), { count: Y, getItemKey: q } = this.options;
        let B = 0;
        for (; B < Y && q(B) !== z; )
          B++;
        if (B < Y) {
          const R = D[B];
          if (R) {
            const J = Math.max(0, R.start + p);
            !_ && J !== this.scrollOffset && (C = J - this.scrollOffset, this.scrollOffset = J);
          }
        }
      }
      _ ? this.pendingScrollAnchor = { kind: "follow", behavior: _ } : C !== null && (this._canWriteScroll() ? this.pendingScrollAnchor = { kind: "anchor", delta: C } : (this._holdOffset += C, this._followAnchor(C)));
    }, this.notify = (c) => {
      var u, d;
      (d = (u = this.options).onChange) == null || d.call(u, this, c);
    }, this.maybeNotify = Qn(
      () => (this.calculateRange(), [
        this.isScrolling,
        this.range ? this.range.startIndex : null,
        this.range ? this.range.endIndex : null
      ]),
      (c) => {
        this.notify(c);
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
      var c;
      this.unsubs.filter(Boolean).forEach((u) => u()), this.unsubs = [], this.observer.disconnect(), this.rafId != null && this.targetWindow && (this.targetWindow.cancelAnimationFrame(this.rafId), this.rafId = null), this.scrollState = null, (c = this._momentumStop) == null || c.restore(), this._momentumStop = null, this.isScrolling = !1, this.scrollDirection = null, this._holdOffset = 0, this.targetWindow && (this._wheelTimer !== null && this.targetWindow.clearTimeout(this._wheelTimer), this._edgeFlushFrame !== null && this.targetWindow.cancelAnimationFrame(this._edgeFlushFrame)), this._wheelTimer = null, this._edgeFlushFrame = null, this._reportedOverscroll = !1, this._trailing = 0, this._clampedAdjustment = null, this.pendingWrite = null, this._ownWriteAt = null, this.scrollElement = null, this.targetWindow = null;
    }, this._didMount = () => () => {
      this.cleanup();
    }, this._willUpdate = () => {
      var c;
      const u = this.options.enabled ? this.options.getScrollElement() : null;
      if (this.scrollElement !== u) {
        if (this.cleanup(), !u) {
          this.maybeNotify();
          return;
        }
        this.scrollElement = u, this.scrollElement && "ownerDocument" in this.scrollElement ? this.targetWindow = this.scrollElement.ownerDocument.defaultView : this.targetWindow = ((c = this.scrollElement) == null ? void 0 : c.window) ?? null, this.elementsCache.forEach((v) => {
          this.observer.observe(v);
        });
        let m = !1;
        if (this.unsubs.push(
          this.options.observeElementRect(this, (v) => {
            this.scrollRect = v, this.maybeNotify(), m && this.measureElement(null);
          })
        ), m = !0, this.unsubs.push(
          this.options.observeElementOffset(this, (v, _) => {
            var O, C, z, p;
            const D = _ ? this._elementMaxScrollOffset() : null;
            this._readTrailing(D);
            const Y = this._reportedOverscroll;
            this._reportedOverscroll = v < 0 || D !== null && v > D + 1;
            const q = v;
            this._lastElementOffset = q, v = this._toLayoutOffset(v);
            const B = this._classifyScrollEvent(
              v,
              _,
              D
            );
            if (B === "spurious") return;
            B === "readBack" ? v = this.pendingWrite.target : B === "clampedReadBack" && ((O = this.scrollState) == null ? void 0 : O.index) != null && // Not `elementMax`: an adapter can report the read-back at rest.
            v < this.getMaxScrollOffset() - 1.5 ? this.scrollState.lastTargetOffset = v : $y({
              kind: B,
              offset: v,
              command: this.scrollState,
              target: () => this.getScrollStateTarget(this.scrollState)
            }) && (this.scrollState = null), this.pendingWrite = null, B === "readBack" || B === "clampedReadBack" || B === "clampedEcho" ? this._ownWriteAt = v : B !== "restEcho" && (this._ownWriteAt = null), this._clampedAdjustment !== null && Math.abs(v - this._clampedAdjustment.maxAtWrite) >= 1.5 && (this._clampedAdjustment = null);
            const R = this.getScrollOffset(), J = this.scrollDirection;
            this.scrollDirection = _ ? R === v ? this.scrollDirection : R < v ? "forward" : "backward" : null, this.scrollOffset = v, this.isScrolling = _;
            const M = this.scrollState;
            if ((M == null ? void 0 : M.phase) === "queued" && B === "external" && _)
              if (Y || this._reportedOverscroll)
                M.samples = [];
              else {
                const Q = this.now();
                M.samples = [
                  ...(M.samples ?? []).filter(
                    (U) => Q - U.t <= 200
                  ),
                  { t: Q, offset: q }
                ], (J !== null && this.scrollDirection !== J || Py(M.samples)) && (this.scrollState = null);
              }
            this._iosGesture.onScroll({
              isScrolling: _,
              ownReadBack: B === "readBack",
              moved: v !== R,
              // Neither our write's read-back nor a frame of our smooth
              // animation: the user or a fling moved it.
              external: B === "external" && ((C = this.scrollState) == null ? void 0 : C.phase) !== "smooth" && ((z = this.scrollState) == null ? void 0 : z.phase) !== "smoothFinishing"
            }) && // The user scrolls: a command still waiting for the tail is
            // theirs to override, like a written one would be.
            ((p = this.scrollState) == null ? void 0 : p.phase) === "queued" && (this.scrollState = null), this._flushHoldIfReady(!0), this._flushHoldAtTop(), this.scrollState && this.scheduleScrollReconcile(), this.maybeNotify();
          })
        ), "addEventListener" in this.scrollElement) {
          const v = this.scrollElement;
          if (this.unsubs.push(this._iosGesture.listen(v)), a1()) {
            const _ = () => {
              const O = this.targetWindow;
              O !== null && (this._wheelTimer !== null && O.clearTimeout(this._wheelTimer), this._wheelTimer = O.setTimeout(() => {
                this._wheelTimer = null, this._flushHoldIfReady(!0), this._retryClampedAdjustment();
              }, 150), this._flushHoldAtTop());
            };
            v.addEventListener("wheel", _, Tr), this.unsubs.push(() => v.removeEventListener("wheel", _));
          }
        }
        this._scrollToOffset(this.getScrollOffset()), this._readTrailing(this._elementMaxScrollOffset()), this.maybeNotify();
      }
      this._noteClampMax();
      const d = this.pendingScrollAnchor;
      if (this.pendingScrollAnchor = null, d && this.scrollElement && this.options.enabled)
        if (d.kind === "anchor")
          this._clampedAdjustment = this._clampedBy(this.getScrollOffset()), this._canWriteScroll() ? Ji(this.scrollState) && !this._landedBeforeAnchor(this.scrollState, d.delta) ? this._clampedAdjustment = null : (this._followAnchor(d.delta), this._scrollToOffset(this.getScrollOffset())) : (this._holdOffset += d.delta, this._followAnchor(d.delta), this.notify(!1));
        else {
          const m = this.scrollState, v = m != null && m.toEnd ? m.onSettled : void 0;
          m && v && (m.onSettled = void 0), this.scrollToEnd({ behavior: d.behavior, onSettled: v });
        }
      this._flushHoldIfReady(!1), this._retryClampedAdjustment(!0);
    }, this._classifyScrollEvent = (c, u, d) => {
      var m;
      return Wy({
        offset: c,
        isScrolling: u,
        elementMax: d,
        holdOffset: this._holdOffset,
        scrollOffset: this.scrollOffset,
        pendingWrite: this.pendingWrite,
        clampedMaxAtWrite: ((m = this._clampedAdjustment) == null ? void 0 : m.maxAtWrite) ?? null,
        ownWriteAt: this._ownWriteAt
      });
    }, this._retryClampedAdjustment = (c = !1) => {
      if (this._clampedAdjustment === null || !this.scrollElement || !this.options.enabled || !this._canWriteScroll())
        return;
      const { target: u, maxAtWrite: d } = this._clampedAdjustment, m = this.getMaxScrollOffset();
      if (m > d + 0.5)
        this._clampedAdjustment = u > m + 0.5 ? { target: u, maxAtWrite: m } : null, this._scrollToOffset(u);
      else if (c && this._isUnscrollable()) {
        this._clampedAdjustment = null;
        const v = this.scrollOffset !== null && this.scrollOffset > 0;
        v && (this.scrollOffset = 0), this.pendingWrite !== null && _a(this.pendingWrite.target, u) && (this.pendingWrite.target = 0), this.scrollState !== null && this.scrollState.index == null && (this.scrollState.lastTargetOffset = 0), v && this.notify(!1);
      }
    }, this._writeAwaitingCommand = () => {
      const c = this.scrollState;
      if (c === null || c.phase !== "queued") return;
      const { behavior: u } = c;
      if (this.getMeasurements(), c.index != null && c.align === "auto") {
        const m = this.getOffsetForIndex(c.index, "auto");
        m && (c.align = m[1]);
      }
      const d = this.getScrollStateTarget(c);
      c.lastTargetOffset = d, this._clampedAdjustment = null, c.phase = dg(
        u,
        c.index != null && _a(d, this.getScrollOffset())
      ), this._scrollToOffset(d, { behavior: u }), this.scheduleScrollReconcile();
    }, this._readElementOffset = () => {
      const c = this.scrollElement;
      if (c == null) return null;
      const { horizontal: u, isRtl: d } = this.options;
      return typeof c.scrollTop == "number" ? u ? c.scrollLeft * (d && -1 || 1) : c.scrollTop : typeof c.scrollY == "number" ? u ? c.scrollX * (d && -1 || 1) : c.scrollY : null;
    }, this._canWriteScroll = () => !(Ms() && this._iosGesture.inMotion()) && !this._reportedOverscroll && this._wheelTimer === null, this._holdAtTop = () => {
      if (this._holdOffset === 0) return !1;
      const c = this._readElementOffset();
      return c !== null && Math.min(c, c + this._holdOffset) < this.options.scrollMargin + 1;
    }, this._flushHoldAtTop = () => {
      const c = this.targetWindow;
      c === null || this._wheelTimer === null || this._edgeFlushFrame !== null || !this._holdAtTop() || (this._edgeFlushFrame = c.requestAnimationFrame(() => {
        this._edgeFlushFrame = c.requestAnimationFrame(() => {
          this._edgeFlushFrame = null, !(this._wheelTimer === null || !this._holdAtTop()) && (c.clearTimeout(this._wheelTimer), this._wheelTimer = null, this._flushHoldIfReady(!0), this._retryClampedAdjustment());
        });
      }));
    }, this._flushHoldIfReady = (c) => {
      var u;
      if (this._holdOffset === 0 || !this.scrollElement || !this.options.enabled || !this._canWriteScroll() || ((u = this.scrollState) == null ? void 0 : u.phase) === "smooth") return;
      this._holdOffset = 0, this.scrollOffset !== null && this.scrollOffset < 0 && (this.scrollOffset = 0), this.notify(c);
      const d = this.getCommandWrittenOffset() ?? this.getScrollOffset();
      this._clampedAdjustment = this._clampedBy(d), this._scrollToOffset(d);
    }, this.rafId = null, this.getSize = () => this.options.enabled ? (this.scrollRect = this.scrollRect ?? this.options.initialRect, this.scrollRect[this.options.horizontal ? "width" : "height"]) : (this.scrollRect = null, 0), this.getScrollOffset = () => this.options.enabled ? (this.scrollOffset = this.scrollOffset ?? (typeof this.options.initialOffset == "function" ? this.options.initialOffset(this) : this.options.initialOffset), this.scrollOffset) : (this.scrollOffset = null, 0), this.getMeasurementOptions = Qn(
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
      (c, u, d, m, v, _, O, C) => (this.prevLanes !== void 0 && this.prevLanes !== _ && (this.lanesChangedFlag = !0), this.prevLanes = _, this.pendingMin = null, {
        count: c,
        paddingStart: u,
        scrollMargin: d,
        getItemKey: m,
        enabled: v,
        lanes: _,
        laneAssignmentMode: O,
        gap: C
      }),
      {
        key: !1
      }
    ), this.isIndexInRange = (c) => c >= 0 && c < this.options.count, this.getMeasurements = Qn(
      () => [this.getMeasurementOptions(), this.itemSizeCacheVersion],
      (c, u) => {
        var d;
        const {
          count: m,
          paddingStart: v,
          scrollMargin: _,
          getItemKey: O,
          enabled: C,
          lanes: z,
          laneAssignmentMode: p,
          gap: D
        } = c;
        this.builtMeasurementOptions = c, this.builtItemSizeCacheVersion = u, this.pendingResizes = [];
        const Y = this.itemSizeCache;
        if (!C)
          return this.measurementsCache = [], this._singleLaneMeasurements = null, this.itemSizeCache.clear(), this.laneAssignments.clear(), this.initialMeasurementsCacheApplied = !1, [];
        if (this.laneAssignments.size > m)
          for (const Q of this.laneAssignments.keys())
            Q >= m && this.laneAssignments.delete(Q);
        this.lanesChangedFlag && (this.lanesChangedFlag = !1, this.lanesSettling = !0, this.measurementsCache = [], this._singleLaneMeasurements = null, this.itemSizeCache.clear(), this.laneAssignments.clear(), this.pendingMin = null), !this.initialMeasurementsCacheApplied && this.measurementsCache.length === 0 && !this.lanesSettling && (this.initialMeasurementsCacheApplied = !0, this.measurementsCache = this.options.initialMeasurementsCache, this.measurementsCache.forEach((Q) => {
          this.itemSizeCache.set(Q.key, Q.size), z > 1 && Q.index >= z && Q.index < m && Number.isInteger(Q.lane) && Q.lane >= 0 && Q.lane < z && O(Q.index) === Q.key && this.laneAssignments.set(Q.index, Q.lane);
        }));
        const q = this.lanesSettling ? 0 : this.pendingMin ?? 0;
        if (this.pendingMin = null, this.lanesSettling && this.measurementsCache.length === m && (this.lanesSettling = !1), z === 1) {
          const Q = m * 2;
          let U = (d = this._singleLaneMeasurements) == null ? void 0 : d.flat;
          if (!U || U.length < Q) {
            const it = new Float64Array(Q);
            U && q > 0 && it.set(U.subarray(0, q * 2)), U = it;
          }
          const k = q === 0 ? new Array(m) : this._singleLaneMeasurements.items.slice();
          let st;
          if (q === 0)
            st = v + _;
          else {
            const it = q - 1;
            st = U[it * 2] + U[it * 2 + 1] + D;
          }
          for (let it = q; it < m; it++) {
            const Yt = O(it);
            k[it] = Yt;
            const wt = Y.get(Yt), Ut = typeof wt == "number" ? wt : this.options.estimateSize(it);
            U[it * 2] = st, U[it * 2 + 1] = Ut, st += Ut + D;
          }
          this._singleLaneMeasurements = { flat: U, items: k };
          const F = ky(k, U);
          return this.measurementsCache = F, F;
        }
        const B = this.measurementsCache.slice(0, q), R = new Array(z).fill(
          void 0
        ), J = new Float64Array(z);
        let M = 0;
        for (let Q = 0; Q < q; Q++) {
          const U = B[Q];
          U && (R[U.lane] === void 0 && M++, R[U.lane] = Q, J[U.lane] = U.end);
        }
        for (let Q = q; Q < m; Q++) {
          const U = O(Q), k = this.laneAssignments.get(Q);
          let st, F;
          const it = p === "estimate" || Y.has(U);
          if (k !== void 0 && this.options.lanes > 1) {
            st = k;
            const Nt = R[st], ft = Nt !== void 0 ? B[Nt] : void 0;
            F = ft ? ft.end + D : v + _;
          } else if (M === z) {
            let Nt = 0, ft = J[0], Z = R[0];
            for (let et = 1; et < z; et++) {
              const L = J[et];
              (L < ft || L === ft && R[et] < Z) && (Nt = et, ft = L, Z = R[et]);
            }
            st = Nt, F = ft + D, it && this.laneAssignments.set(Q, st);
          } else
            st = Q % this.options.lanes, F = v + _, it && this.laneAssignments.set(Q, st);
          const Yt = Y.get(U), wt = typeof Yt == "number" ? Yt : this.options.estimateSize(Q), Ut = F + wt;
          B[Q] = {
            index: Q,
            start: F,
            size: wt,
            end: Ut,
            key: U,
            lane: st
          }, R[st] === void 0 && M++, R[st] = Q, J[st] = Ut;
        }
        return this.measurementsCache = B, B;
      },
      {
        key: !1,
        debug: () => this.options.debug
      }
    ), this.calculateRange = Qn(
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
      (c, u, d, m, v, _) => {
        if (c.length === 0 || u === 0)
          return this.range = null, null;
        const O = Math.max(v + _ - u, 0);
        return this.range = y1(
          c,
          u,
          Math.min(d, O),
          m,
          // Pass the typed array so binary search + forward-walk can read
          // start/end directly from Float64Array, skipping the Proxy traps.
          m === 1 && this._singleLaneMeasurements !== null ? this._singleLaneMeasurements.flat : null
        ), this.range;
      },
      {
        key: !1,
        debug: () => this.options.debug
      }
    ), this.getVirtualIndexes = Qn(
      () => {
        let c = null, u = null;
        const d = this.calculateRange();
        return d && (c = d.startIndex, u = d.endIndex), this.maybeNotify.updateDeps([this.isScrolling, c, u]), [
          this.options.rangeExtractor,
          this.options.overscan,
          this.options.count,
          c,
          u,
          this.options.lanes
        ];
      },
      (c, u, d, m, v, _) => m === null || v === null ? [] : c({
        startIndex: m,
        endIndex: v,
        overscan: u,
        count: d,
        lanes: _
      }),
      {
        key: !1,
        debug: () => this.options.debug
      }
    ), this.indexFromElement = (c) => {
      const u = this.options.indexAttribute, d = c.getAttribute(u);
      return d ? parseInt(d, 10) : (console.warn(
        `Missing attribute name '${u}={index}' on measured element.`
      ), -1);
    }, this.shouldMeasureDuringScroll = (c) => {
      var u;
      if (!Ji(this.scrollState))
        return !0;
      const d = this.scrollState.index ?? ((u = this.getVirtualItemForOffset(this.scrollState.lastTargetOffset)) == null ? void 0 : u.index);
      if (d !== void 0 && this.range) {
        const m = Math.max(
          this.options.overscan,
          Math.ceil((this.range.endIndex - this.range.startIndex) / 2)
        ), v = Math.max(0, d - m), _ = Math.min(
          this.options.count - 1,
          d + m
        );
        return c >= v && c <= _;
      }
      return !0;
    }, this.dropDisconnected = () => {
      this.elementsCache.forEach((c, u) => {
        c.isConnected || (this.observer.unobserve(c), this.elementsCache.delete(u));
      });
    }, this.measureElement = (c) => {
      if (!c) {
        this.dropDisconnected(), this._dropQueued || (this._dropQueued = !0, queueMicrotask(() => {
          this._dropQueued = !1, this.dropDisconnected();
        }));
        return;
      }
      if (!c.isConnected && !c.getAttribute(this.options.indexAttribute)) {
        const v = this.observer.isDelivering();
        queueMicrotask(() => {
          c.getAttribute(this.options.indexAttribute) ? v ? this.observer.asDelivery(() => this.measureElement(c)) : this.measureElement(c) : this.indexFromElement(c);
        });
        return;
      }
      const u = this.indexFromElement(c);
      if (!this.isIndexInRange(u)) return;
      const d = this.options.getItemKey(u), m = this.elementsCache.get(d);
      if (m !== c) {
        m && this.observer.unobserve(m);
        const v = this.elementKeys.get(c);
        v !== void 0 && this.elementsCache.get(v) === c && (this.elementsCache.delete(v), this.observer.unobserve(c)), this.observer.observe(c), this.elementsCache.set(d, c), this.elementKeys.set(c, d), v !== void 0 ? this._remountedNodes.delete(c) : m === void 0 && this.itemSizeCache.has(d) && this._remountedNodes.add(c);
      }
      c.isConnected && (!this.isScrolling || this.scrollState) && this.shouldMeasureDuringScroll(u) && this.resizeItem(u, this.options.measureElement(c, void 0, this));
    }, this.onlyPendingResizesSinceBuild = () => this.itemSizeCacheVersion === this.builtItemSizeCacheVersion + this.pendingResizes.length, this.canShiftFromPendingResizes = () => this.options.lanes === 1 && this._singleLaneMeasurements !== null && this.shouldAdjustScrollPositionOnItemSizeChange === void 0 && !this.lanesChangedFlag && !this.lanesSettling && this.getMeasurementOptions() === this.builtMeasurementOptions && this.onlyPendingResizesSinceBuild(), this.resizeItem = (c, u) => {
      var d, m, v;
      if (!this.isIndexInRange(c)) return;
      (this.getMeasurementOptions() !== this.builtMeasurementOptions || !this.onlyPendingResizesSinceBuild()) && this.getMeasurements();
      let _ = 0;
      if ((d = this._resizeBatch) != null && d.sync)
        if (this.canShiftFromPendingResizes())
          for (const q of this.pendingResizes)
            q.index < c && (_ += q.delta);
        else
          this.getMeasurements();
      let O, C, z;
      const p = (m = this._singleLaneMeasurements) == null ? void 0 : m.flat;
      if (this.options.lanes === 1 && p != null)
        z = this.options.getItemKey(c), C = p[c * 2] + _, O = p[c * 2 + 1];
      else {
        const q = this.measurementsCache[c];
        if (!q) return;
        z = q.key, C = q.start, O = q.size;
      }
      const D = this.itemSizeCache.get(z) ?? O, Y = u - D;
      if (Y !== 0) {
        const q = this.options.anchorTo === "end" && !Ji(this.scrollState) && this.getVirtualDistanceFromEnd() <= this.options.scrollEndThreshold, B = q ? this._getLayoutTotalSize() : 0, R = this.getScrollOffset(), M = this._measuringRemount || !this.itemSizeCache.has(z) ? (
          // First measurement: compensate any item whose top sits above the
          // fold — the estimate→actual delta must be corrected regardless of
          // scroll direction, since the whole estimated block was above it.
          // The same holds for a remounted row: the cached size is all the
          // layout had for it while it was out of the range.
          C < R
        ) : (
          // Re-measurement: only compensate an item that is ENTIRELY above the
          // fold. An item that merely *spans* the fold (top above, bottom
          // below — e.g. a streaming chat message growing at its bottom)
          // changes size *below* the anchor point, so shifting scrollTop by the
          // delta would drag the viewport downward on every growth (#1218).
          // Also skip during backward scroll to avoid the "items jump while
          // scrolling up" cascade.
          C + D <= R && this.scrollDirection !== "backward"
        ), Q = !Ji(this.scrollState) && (this.shouldAdjustScrollPositionOnItemSizeChange !== void 0 ? this.shouldAdjustScrollPositionOnItemSizeChange(
          // The callback expects a VirtualItem; build one lazily only
          // when the consumer actually supplied a custom predicate.
          this.measurementsCache[c] ?? {
            index: c,
            key: z,
            start: C,
            size: O,
            end: C + O,
            lane: 0
          },
          Y,
          this
        ) : M);
        (this.pendingMin === null || c < this.pendingMin) && (this.pendingMin = c), this.itemSizeCache.set(z, u), this.itemSizeCacheVersion++, this.pendingResizes.push({ index: c, delta: Y });
        let U = !1;
        if (this._awaitingCommandReadBack() || (q ? U = this.applyScrollAdjustment(
          this._getLayoutTotalSize() - B
        ) : Q && (U = this.applyScrollAdjustment(Y))), this._resizeBatch) {
          this._resizeBatch.notify = !0, (v = this._resizeBatch).sync || (v.sync = U);
          return;
        }
        this.notify(U), this._noteClampMax(), this._flushHoldIfReady(!0), this._retryClampedAdjustment();
      } else if (!this.options.useCachedMeasurements && (this.itemSizeCache.has(z) || this.itemSizeCache.set(z, u), this.options.lanes > 1 && !this.laneAssignments.has(c))) {
        const q = this.getMeasurements()[c];
        q && this.laneAssignments.set(c, q.lane);
      }
    }, this.getVirtualItems = Qn(
      () => [this.getVirtualIndexes(), this.getMeasurements(), this._holdOffset],
      (c, u, d) => {
        const m = [];
        for (let v = 0, _ = c.length; v < _; v++) {
          const O = c[v], C = u[O];
          m.push(
            d === 0 ? C : {
              ...C,
              start: C.start - d,
              end: C.end - d
            }
          );
        }
        return m;
      },
      {
        key: !1,
        debug: () => this.options.debug
      }
    ), this.getVirtualItemForOffset = (c) => {
      var u;
      const d = this.getMeasurements();
      if (d.length === 0)
        return;
      const m = (u = this._singleLaneMeasurements) == null ? void 0 : u.flat, v = this.options.lanes === 1 && m != null, _ = Cg(
        0,
        d.length - 1,
        v ? (O) => m[O * 2] : (O) => rg(d[O]).start,
        c
      );
      return rg(d[_]);
    }, this._noteClampMax = () => {
      if (!this._awaitingCommandReadBack()) return;
      const c = this._elementMaxScrollOffset();
      if (c === null) return;
      const u = this.pendingWrite, d = Math.max(c, 0) + this._holdOffset;
      if (d >= u.target) return;
      const m = u.lowMaxes ?? (u.lowMaxes = []);
      m[m.length - 1] !== d && m.push(d);
    }, this.getMaxScrollOffset = () => (this._elementMaxScrollOffset() ?? 0) + this._holdOffset, this._toLayoutOffset = (c) => {
      var u;
      let d = c + this._holdOffset;
      return ((u = this.pendingScrollAnchor) == null ? void 0 : u.kind) === "anchor" && (d += this.pendingScrollAnchor.delta), d;
    }, this._readTrailing = (c) => {
      if (c === null) return;
      const u = c + this.getSize() - this._drawnListEnd;
      this._trailing = u > 0 ? u : 0;
    }, this._elementMaxScrollOffset = () => {
      const c = this.scrollElement;
      if (c === null) return null;
      if ("scrollHeight" in c)
        return this.options.horizontal ? c.scrollWidth - c.clientWidth : c.scrollHeight - c.clientHeight;
      if ("document" in c) {
        const u = c.document.documentElement;
        return this.options.horizontal ? u.scrollWidth - c.innerWidth : u.scrollHeight - c.innerHeight;
      }
      return null;
    }, this._momentumStop = null, this._stopMomentum = (c) => {
      const u = this.scrollElement, d = this.targetWindow;
      if (u === null || d === null) return;
      const m = "document" in u ? u.document.scrollingElement : u;
      if (!(m != null && m.style)) return;
      if (this._momentumStop) {
        this._momentumStop.done = c;
        return;
      }
      const { style: v } = m, _ = this.options.horizontal ? "overflow-x" : "overflow-y", O = v.getPropertyValue(_), C = v.getPropertyPriority(_), z = () => this.options.horizontal ? m.clientHeight : m.clientWidth, p = z();
      if (v.setProperty(_, "hidden", "important"), z() !== p) {
        v.setProperty(_, O, C);
        return;
      }
      const D = {
        // False when the app replaced the hidden value: the fling may not
        // have stopped.
        restore: () => v.getPropertyValue(_) !== "hidden" || v.getPropertyPriority(_) !== "important" ? !1 : (v.setProperty(_, O, C), !0),
        done: c
      };
      this._momentumStop = D, d.requestAnimationFrame(
        () => d.requestAnimationFrame(() => {
          this._momentumStop === D && (this._momentumStop = null, D.restore() && D.done());
        })
      );
    }, this._isUnscrollable = () => {
      if (this._getLayoutTotalSize() + this.options.scrollMargin - this.getSize() > 0 || this._drawnListEnd !== Math.max(this._getLayoutTotalSize() - this._holdOffset, 0) + this.options.scrollMargin)
        return !1;
      const u = this._elementMaxScrollOffset();
      return u !== null && u <= 0.5;
    }, this._clampedBy = (c) => {
      const u = this._elementMaxScrollOffset();
      if (u === null) return null;
      const d = u + this._holdOffset;
      return c > d + 0.5 ? { target: c, maxAtWrite: d } : null;
    }, this.getVirtualDistanceFromEnd = () => Math.max(
      this._getLayoutTotalSize() + this.options.scrollMargin - this.getSize() - this.getScrollOffset(),
      0
    ), this.getDistanceFromEnd = () => Math.max(this.getMaxScrollOffset() - this.getScrollOffset(), 0), this.isAtEnd = (c = this.options.scrollEndThreshold) => this.getDistanceFromEnd() <= c, this.getOffsetForAlignment = (c, u, d = 0) => {
      if (!this.scrollElement) return 0;
      const m = this.getSize(), v = this.getScrollOffset();
      u === "auto" && (u = c >= v + m ? "end" : "start"), u === "center" ? c += (d - m) / 2 : u === "end" && (c -= m);
      const _ = this.getMaxScrollOffset();
      return Math.max(Math.min(_, c), 0);
    }, this.getOffsetForIndex = (c, u = "auto") => {
      c = Math.max(0, Math.min(c, this.options.count - 1));
      const d = this.getSize(), m = this.getScrollOffset(), v = this.getMeasurements()[c];
      if (!v) return;
      if (u === "auto") {
        const O = m + this.options.scrollPaddingStart, C = m + d - this.options.scrollPaddingEnd, z = d > 0 && v.size > C - O;
        if (z && v.start <= O && v.end >= C)
          return [m, u];
        if (v.end >= C)
          u = z ? "start" : "end";
        else if (v.start <= O)
          u = "start";
        else
          return [m, u];
      }
      if (u === "end" && c === this.options.count - 1) {
        const O = this.getMaxScrollOffset(), C = O - this.options.paddingEnd + this.options.scrollPaddingEnd;
        return [Math.max(Math.min(C, O), 0), u];
      }
      const _ = u === "end" ? v.end + this.options.scrollPaddingEnd : v.start - this.options.scrollPaddingStart;
      return [
        this.getOffsetForAlignment(_, u, v.size),
        u
      ];
    }, this.scrollToOffset = (c, {
      align: u = "start",
      behavior: d = "auto",
      onSettled: m
    } = {}) => {
      this._startScroll(
        { index: null, align: u },
        this.getOffsetForAlignment(c, u),
        d,
        "absolute",
        m
      );
    }, this.scrollToIndex = (c, {
      align: u = "auto",
      behavior: d = "auto",
      onSettled: m
    } = {}) => {
      c = Math.max(0, Math.min(c, this.options.count - 1));
      const v = this.getOffsetForIndex(c, u);
      if (!v) {
        m && queueMicrotask(() => m(!1));
        return;
      }
      const [_, O] = v;
      this._startScroll({ index: c, align: O }, _, d, "absolute", m);
    }, this.scrollBy = (c, { behavior: u = "auto", onSettled: d } = {}) => {
      const m = this.getOffsetForAlignment(
        (this.getCommandWrittenOffset() ?? this.getScrollOffset()) + c,
        "start"
      );
      this._startScroll(
        { index: null, align: "start" },
        m,
        u,
        "relative",
        d
      );
    }, this.scrollToEnd = ({ behavior: c = "auto", onSettled: u } = {}) => {
      if (this.options.count > 0) {
        this._startScroll(
          { index: this.options.count - 1, align: "end", toEnd: !0 },
          Math.max(this.getMaxScrollOffset(), 0),
          c,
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
        c,
        "absolute",
        u
      );
    }, this.cancelScroll = () => {
      this.rafId != null && this.targetWindow && (this.targetWindow.cancelAnimationFrame(this.rafId), this.rafId = null), this.scrollState = null;
    }, this.getTotalSize = () => {
      const c = Math.max(this._getLayoutTotalSize() - this._holdOffset, 0);
      return this._drawnListEnd = c + this.options.scrollMargin, c;
    }, this._getLayoutTotalSize = () => {
      var c, u;
      const d = this.getMeasurements();
      let m;
      if (d.length === 0)
        m = this.options.scrollMargin + this.options.paddingStart;
      else if (this.options.lanes === 1) {
        const v = d.length - 1, _ = (c = this._singleLaneMeasurements) == null ? void 0 : c.flat;
        _ != null ? m = _[v * 2] + _[v * 2 + 1] : m = ((u = d[v]) == null ? void 0 : u.end) ?? 0;
      } else {
        const v = Array(this.options.lanes).fill(null);
        let _ = d.length - 1;
        for (; _ >= 0 && v.some((O) => O === null); ) {
          const O = d[_];
          v[O.lane] === null && (v[O.lane] = O.end), _--;
        }
        m = Math.max(...v.filter((O) => O !== null));
      }
      return Math.max(
        m - this.options.scrollMargin + this.options.paddingEnd,
        0
      );
    }, this.takeSnapshot = () => {
      const c = [];
      if (this.itemSizeCache.size === 0) return c;
      const u = this.getMeasurements();
      for (const d of u)
        d && this.itemSizeCache.has(d.key) && c.push({
          index: d.index,
          key: d.key,
          start: d.start,
          size: d.size,
          end: d.end,
          lane: d.lane
        });
      return c;
    }, this._scrollToOffset = (c, {
      adjustments: u,
      behavior: d
    } = {}) => {
      const m = {
        target: c + (u ?? 0),
        smooth: d === "smooth"
      };
      return this.pendingWrite = m, this.options.scrollToFn(
        c - this._holdOffset,
        { behavior: d, adjustments: u },
        this
      ), m;
    }, this.getCommandWrittenOffset = () => this.scrollState !== null && this.pendingWrite !== null && !this.pendingWrite.smooth ? this.pendingWrite.target : null, this._awaitingCommandReadBack = () => {
      const c = this.getCommandWrittenOffset();
      return !(Ms() && this._iosGesture.dragging()) && c !== null && !_a(c, this.getScrollOffset());
    }, this._followOffsetTarget = (c) => {
      this.scrollState !== null && this.scrollState.index == null && (this.scrollState.lastTargetOffset += c);
    }, this._landedBeforeAnchor = (c, u) => c.phase !== "queued" && (c.stableFrames > 0 || _a(this.getScrollOffset() - u, c.lastTargetOffset)), this._followAnchor = (c) => {
      this._followOffsetTarget(c);
      const u = this.scrollState;
      (u == null ? void 0 : u.index) != null && !u.toEnd && this._landedBeforeAnchor(u, c) && (u.reached = !0, this.scrollState = null);
    }, this.measure = () => {
      this.pendingMin = null, this.itemSizeCache.clear(), this.laneAssignments.clear(), this.itemSizeCacheVersion++, this.notify(!1);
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
    const c = this._scrollState;
    if (this._scrollState = h, c !== null && c !== h && c.onSettled) {
      const { onSettled: u, reached: d = !1 } = c;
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
  applyScrollAdjustment(h, c) {
    if (h === 0) return !1;
    if (this._followOffsetTarget(h), this._canWriteScroll()) {
      const u = this.getScrollOffset();
      this._clampedAdjustment = this._clampedBy(u + h);
      const d = this._scrollToOffset(u, {
        adjustments: h,
        behavior: c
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
    const c = h.index == null ? void 0 : h.toEnd ? [Math.max(this.getMaxScrollOffset(), 0)] : this.getOffsetForIndex(h.index, h.align);
    return c ? c[0] : h.lastTargetOffset;
  }
  reconcileScroll() {
    if (!this.scrollState || !this.scrollElement) return;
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
    if (!m && _a(u, this.getScrollOffset())) {
      if (this.scrollState.phase === "smooth" ? this.scrollState.phase = "smoothLanded" : this.scrollState.phase === "smoothFinishing" && (this.scrollState.phase = "instant"), this.scrollState.stableFrames++, this.scrollState.stableFrames >= d) {
        const v = this.scrollState;
        v.reached = !0, this.getScrollOffset() !== u && this._scrollToOffset(u, { behavior: "auto" }), this.scrollState === v && (this.scrollState = null);
        return;
      }
    } else if (this.scrollState.stableFrames = 0, m) {
      const v = this.getSize() || 600, _ = Math.abs(u - this.getScrollOffset()), O = Ji(this.scrollState) && _ > v;
      this.scrollState.lastTargetOffset = u, O ? this.scrollState.phase = "smooth" : this.scrollState.phase === "smooth" ? this.scrollState.phase = "smoothFinishing" : this.scrollState.phase === "smoothLanded" && (this.scrollState.phase = "instant"), this._scrollToOffset(u, {
        behavior: O ? "smooth" : "auto"
      });
    }
    this.scheduleScrollReconcile();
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
  _startScroll(h, c, u, d, m) {
    this._wheelTimer !== null && this.targetWindow && (this.targetWindow.clearTimeout(this._wheelTimer), this._wheelTimer = null, this.scrollState = null, this._flushHoldIfReady(!0)), this.pendingScrollAnchor = null, this._clampedAdjustment = null;
    const v = this._iosGesture.tail();
    if (d === "absolute" && v !== null) {
      if (v === "fling" && l1()) {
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
          lastTargetOffset: c,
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
    c < this._holdOffset && this._canWriteScroll() && (this.scrollState = null, this._flushHoldIfReady(!0), this._clampedAdjustment = null, c = Math.min(c, Math.max(this.getMaxScrollOffset(), 0))), this.scrollState = {
      ...h,
      startedAt: this.now(),
      lastTargetOffset: c,
      stableFrames: 0,
      behavior: u,
      phase: dg(
        u,
        h.index != null && _a(c, this.getScrollOffset())
      ),
      onSettled: m
    }, this._scrollToOffset(c, { behavior: u }), this.scheduleScrollReconcile();
  }
}
const Cg = (o, h, c, u) => {
  for (; o <= h; ) {
    const d = (o + h) / 2 | 0, m = c(d);
    if (m < u)
      o = d + 1;
    else if (m > u)
      h = d - 1;
    else
      return d;
  }
  return o > 0 ? o - 1 : 0;
};
function v1(o, h, c) {
  let u = 0;
  for (; u <= h; ) {
    const d = (u + h) / 2 | 0, m = o[d * 2];
    if (m < c)
      u = d + 1;
    else if (m > c)
      h = d - 1;
    else
      return d;
  }
  return u > 0 ? u - 1 : 0;
}
function y1(o, h, c, u, d) {
  const m = o.length - 1;
  if (o.length <= u)
    return { startIndex: 0, endIndex: m };
  if (u === 1 && d !== null) {
    const C = v1(
      d,
      m,
      c
    );
    let z = C;
    const p = c + h;
    for (; z < m && d[z * 2] + d[z * 2 + 1] < p; )
      z++;
    return { startIndex: C, endIndex: z };
  }
  let _ = Cg(0, m, (C) => o[C].start, c), O = _;
  if (u === 1)
    for (; O < m && o[O].end < c + h; )
      O++;
  else if (u > 1) {
    const C = Array(u).fill(0);
    for (; O < m && C.some((p) => p < c + h); ) {
      const p = o[O];
      C[p.lane] = p.end, O++;
    }
    const z = Array(u).fill(c + h);
    for (; _ >= 0 && z.some((p) => p >= c); ) {
      const p = o[_];
      z[p.lane] = p.start, _--;
    }
    _ = Math.max(0, _ - _ % u), O = Math.min(m, O + (u - 1 - O % u));
  }
  return { startIndex: _, endIndex: O };
}
const Sr = typeof document < "u" ? X.useLayoutEffect : X.useEffect;
function p1({
  useFlushSync: o = !0,
  directDomUpdates: h = !1,
  directDomUpdatesMode: c = "transform",
  ...u
}) {
  const [, d] = X.useReducer((Y) => Y + 1, 0), m = X.useRef(d).current, v = X.useRef({
    enabled: h,
    mode: c,
    container: null,
    lastSize: null,
    // Keyed by the element itself so a remounted node (same key, new DOM
    // node — e.g. when `enabled` is toggled off then on) is treated as fresh
    // and gets its style written.
    lastPositions: /* @__PURE__ */ new WeakMap(),
    prevRange: null
  });
  v.current.enabled = h, v.current.mode = c;
  const _ = X.useRef(!1), O = (Y) => {
    const q = v.current;
    if (!q.enabled || !q.container) return;
    const B = Y.getTotalSize();
    if (B !== q.lastSize) {
      q.lastSize = B;
      const R = Y.options.horizontal ? "width" : "height";
      q.container.style[R] = `${B}px`;
    }
  }, C = (Y, q, B) => {
    const R = v.current, J = !!Y.options.horizontal, M = q.start - Y.options.scrollMargin;
    R.lastPositions.get(B) !== M && (R.lastPositions.set(B, M), R.mode === "transform" ? B.style.transform = J ? `translate3d(${M}px, 0, 0)` : `translate3d(0, ${M}px, 0)` : B.style[J ? "left" : "top"] = `${M}px`);
  }, z = (Y) => {
    const q = v.current;
    if (!(!q.enabled || !q.container)) {
      O(Y);
      for (const B of Y.getVirtualItems()) {
        const R = Y.elementsCache.get(B.key);
        R && C(Y, B, R);
      }
    }
  }, p = {
    ...u,
    onChange: (Y, q) => {
      var B;
      const R = v.current;
      let J = !0;
      if (R.enabled) {
        z(Y);
        const M = Y.range, Q = R.prevRange;
        J = !Q || Q.isScrolling !== Y.isScrolling || Q.startIndex !== (M == null ? void 0 : M.startIndex) || Q.endIndex !== (M == null ? void 0 : M.endIndex), J && (R.prevRange = M ? {
          startIndex: M.startIndex,
          endIndex: M.endIndex,
          isScrolling: Y.isScrolling
        } : null);
      }
      J && (o && q && !_.current ? Ky.flushSync(m) : m()), (B = u.onChange) == null || B.call(u, Y, q);
    }
  }, [D] = X.useState(() => {
    const Y = new g1(p), q = Y.measureElement;
    return Y.measureElement = (B) => {
      _.current = !0;
      try {
        q(B);
      } finally {
        _.current = !1;
      }
      const R = v.current;
      if (B !== null && R.enabled && R.container) {
        const J = Y.measurementsCache[Y.indexFromElement(B)];
        J && C(Y, J, B);
      }
    }, Object.assign(Y, {
      containerRef: (B) => {
        const R = v.current;
        R.container = B, R.lastSize = null, B !== null && z(Y);
      }
    });
  });
  return D.setOptions(p), Sr(() => D._didMount(), []), Sr(() => (O(D), D._willUpdate())), Sr(() => {
    z(D);
  }), D;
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
async function Jt(o, h = {}, c) {
  return window.__TAURI_INTERNALS__.invoke(o, h, c);
}
function hg(o, h = "asset") {
  return window.__TAURI_INTERNALS__.convertFileSrc(o, h);
}
function _1() {
  return !!(globalThis || window).isTauri;
}
var mg;
(function(o) {
  o.WINDOW_RESIZED = "tauri://resize", o.WINDOW_MOVED = "tauri://move", o.WINDOW_CLOSE_REQUESTED = "tauri://close-requested", o.WINDOW_DESTROYED = "tauri://destroyed", o.WINDOW_FOCUS = "tauri://focus", o.WINDOW_BLUR = "tauri://blur", o.WINDOW_SCALE_FACTOR_CHANGED = "tauri://scale-change", o.WINDOW_THEME_CHANGED = "tauri://theme-changed", o.WINDOW_CREATED = "tauri://window-created", o.WINDOW_SUSPENDED = "tauri://suspended", o.WINDOW_RESUMED = "tauri://resumed", o.WEBVIEW_CREATED = "tauri://webview-created", o.DRAG_ENTER = "tauri://drag-enter", o.DRAG_OVER = "tauri://drag-over", o.DRAG_DROP = "tauri://drag-drop", o.DRAG_LEAVE = "tauri://drag-leave";
})(mg || (mg = {}));
async function E1(o, h) {
  window.__TAURI_EVENT_PLUGIN_INTERNALS__.unregisterListener(o, h), await Jt("plugin:event|unlisten", {
    event: o,
    eventId: h
  });
}
async function gg(o, h, c) {
  var u;
  const d = (u = void 0) !== null && u !== void 0 ? u : { kind: "Any" };
  return Jt("plugin:event|listen", {
    event: o,
    target: d,
    handler: b1(h)
  }).then((m) => async () => E1(o, m));
}
async function vg(o = {}) {
  return typeof o == "object" && Object.freeze(o), await Jt("plugin:dialog|save", { options: o });
}
const x1 = (o) => (o.match(/\d+[xX]\d+|[A-Z]?[a-z]+|[A-Z]|\d+/g) ?? []).join("-").toLowerCase();
function T1(o, h, c = []) {
  if (h == null)
    throw new Error("[lucide]: iconNode is required when icon name is used");
  return {
    name: x1(o),
    size: 24,
    node: h,
    ...c.length > 0 ? { aliases: c } : {}
  };
}
const z1 = (o) => {
  let h = "", c = !1;
  for (const u of o) {
    if (u === "-" || u === "_" || u <= " ") {
      c = h.length > 0;
      continue;
    }
    h.length === 0 ? h += u.toLowerCase() : h += c ? u.toUpperCase() : u, c = !1;
  }
  return h;
}, O1 = (o) => {
  const h = z1(o);
  return h.charAt(0).toUpperCase() + h.slice(1);
}, zr = (...o) => {
  const h = /* @__PURE__ */ new Set();
  for (const c of o)
    if (typeof c == "string")
      for (const u of c.split(/\s+/))
        u && h.add(u);
  return [...h].join(" ");
}, Zn = {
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
function br(o) {
  return o != null;
}
function N1(o, h = {}) {
  var D, Y;
  const c = h.attributeNames ?? {}, u = (q) => c[q] ?? q, d = o.size ?? o.width ?? Zn.width, m = o.size ?? o.height ?? Zn.height, v = ((D = o.aliases) == null ? void 0 : D.filter((q) => typeof q == "string" && q.trim() !== "").map((q) => `lucide-${q}`)) ?? [], _ = [...o.name ? [`lucide-${o.name}`] : [], ...v], O = ((Y = h.className) == null ? void 0 : Y.split(" ").filter(Boolean)) ?? [], C = h.includeDefaultClasses === !1 ? zr(...O) : zr("lucide", ..._, ...O);
  let z = h.strokeWidth ?? Zn["stroke-width"];
  if (h.absoluteStrokeWidth) {
    const q = Number(z) * Number(o.size ?? o.width ?? Zn.width) / Number(h.size ?? h.width ?? Zn.width);
    Number.isFinite(q) && (z = q);
  }
  return [
    "svg",
    {
      ...Object.entries(Zn).reduce((q, [B, R]) => (q[u(B)] = R, q), {}),
      ..."color" in h && h.color && {
        [u("stroke")]: h.color
      },
      ..."size" in h && br(h.size) && {
        [u("width")]: h.size,
        [u("height")]: h.size
      },
      ..."width" in h && br(h.width) && {
        [u("width")]: h.width
      },
      ..."height" in h && br(h.height) && {
        [u("height")]: h.height
      },
      [u("stroke-width")]: z,
      ...C && {
        [u("class")]: C
      },
      [u("viewBox")]: `0 0 ${d} ${m}`,
      ...h.hasA11yProp === !1 ? {
        [u("aria-hidden")]: "true"
      } : {},
      ..."attributes" in h && h.attributes
    },
    o.node.map((q) => {
      const [B, R, J] = q, M = h.nonScalingStroke ? { [u("vector-effect")]: "non-scaling-stroke", ...R } : R;
      return J ? [B, M, J] : [B, M];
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
const A1 = (o) => {
  if (o == null || typeof o != "object")
    return !1;
  for (const h in o)
    if (Object.prototype.hasOwnProperty.call(o, h) && (h.startsWith("aria-") || h === "role" || h === "title") && o[h] != null)
      return !0;
  return !1;
}, M1 = X.createContext({}), C1 = () => X.useContext(M1), D1 = X.forwardRef(
  ({
    color: o,
    size: h,
    width: c,
    height: u,
    strokeWidth: d,
    absoluteStrokeWidth: m,
    nonScalingStroke: v,
    className: _ = "",
    children: O,
    iconNode: C = [],
    icon: z = {
      node: C,
      aliases: [],
      size: 24
    },
    ...p
  }, D) => {
    const {
      size: Y = 24,
      strokeWidth: q = 2,
      absoluteStrokeWidth: B = !1,
      nonScalingStroke: R = !1,
      color: J = "currentColor",
      className: M = ""
    } = C1() ?? {}, Q = A1(p), [U, k, st = []] = j1(z, {
      color: o ?? J,
      width: c ?? h ?? Y,
      height: u ?? h ?? Y,
      strokeWidth: d ?? q,
      absoluteStrokeWidth: m ?? B,
      nonScalingStroke: v ?? R,
      className: zr(M, _),
      hasA11yProp: Q,
      attributes: p
    });
    return X.createElement(
      U,
      {
        ref: D,
        ...k
      },
      [
        ...st.map(([F, it]) => X.createElement(F, it)),
        ...Array.isArray(O) ? O : [O]
      ]
    );
  }
);
function Ae(o, h = [], c = []) {
  const u = typeof o == "string" ? T1(o, h, c) : o, d = X.forwardRef(
    ({ className: m, ...v }, _) => X.createElement(D1, {
      ref: _,
      icon: u,
      className: m,
      ...v
    })
  );
  return u.name && (d.displayName = O1(u.name)), d;
}
const Dg = {
  name: "ban",
  size: 24,
  node: [
    ["circle", { cx: "12", cy: "12", r: "10", key: "1mglay" }],
    ["path", { d: "M4.929 4.929 19.07 19.071", key: "196cmz" }]
  ]
};
Dg.node;
const R1 = Ae(Dg), Rg = {
  name: "check",
  size: 24,
  node: [["path", { d: "M20 6 9 17l-5-5", key: "1gmf2c" }]]
};
Rg.node;
const U1 = Ae(Rg), Ug = {
  name: "chevron-down",
  size: 24,
  node: [["path", { d: "m6 9 6 6 6-6", key: "qrunsl" }]]
};
Ug.node;
const H1 = Ae(Ug), Hg = {
  name: "download",
  size: 24,
  node: [
    ["path", { d: "M12 15V3", key: "m9g1x1" }],
    ["path", { d: "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4", key: "ih7n3h" }],
    ["path", { d: "m7 10 5 5 5-5", key: "brsn70" }]
  ]
};
Hg.node;
const _r = Ae(Hg), wg = {
  name: "image",
  size: 24,
  node: [
    ["rect", { width: "18", height: "18", x: "3", y: "3", rx: "2", ry: "2", key: "1m3agn" }],
    ["circle", { cx: "9", cy: "9", r: "2", key: "af1f0g" }],
    ["path", { d: "m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21", key: "1xmnt7" }]
  ]
};
wg.node;
const Kn = Ae(wg), qg = {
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
qg.node;
const ki = Ae(qg), Bg = {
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
Bg.node;
const yg = Ae(Bg), Lg = {
  name: "refresh-cw",
  size: 24,
  node: [
    ["path", { d: "M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8", key: "v9h5vc" }],
    ["path", { d: "M21 3v5h-5", key: "1q7to0" }],
    ["path", { d: "M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16", key: "3uifl3" }],
    ["path", { d: "M8 16H3v5", key: "1cv678" }]
  ]
};
Lg.node;
const Or = Ae(Lg), Gg = {
  name: "search",
  size: 24,
  node: [
    ["path", { d: "m21 21-4.34-4.34", key: "14j7rj" }],
    ["circle", { cx: "11", cy: "11", r: "8", key: "4ej97u" }]
  ]
};
Gg.node;
const w1 = Ae(Gg), Yg = {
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
Yg.node;
const pg = Ae(Yg), Vg = {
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
Vg.node;
const Sg = Ae(Vg), Qg = {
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
Qg.node;
const q1 = Ae(Qg), Xg = {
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
Xg.node;
const Nr = Ae(Xg), Zg = {
  name: "x",
  size: 24,
  node: [
    ["path", { d: "M18 6 6 18", key: "1bl5f8" }],
    ["path", { d: "m6 6 12 12", key: "d8bk6v" }]
  ]
};
Zg.node;
const Cr = Ae(Zg), bg = {
  imagesGenerated: "images://generated",
  imagesJob: "images://job"
}, _g = (o) => {
  let h;
  const c = /* @__PURE__ */ new Set(), u = (C, z) => {
    const p = typeof C == "function" ? C(h) : C;
    if (!Object.is(p, h)) {
      const D = h;
      h = z ?? (typeof p != "object" || p === null) ? p : Object.assign({}, h, p), c.forEach((Y) => Y(h, D));
    }
  }, d = () => h, _ = { setState: u, getState: d, getInitialState: () => O, subscribe: (C) => (c.add(C), () => c.delete(C)) }, O = h = o(u, d, _);
  return _;
}, B1 = ((o) => o ? _g(o) : _g), L1 = (o) => o;
function G1(o, h = L1) {
  const c = yr.useSyncExternalStore(
    o.subscribe,
    yr.useCallback(() => h(o.getState()), [o, h]),
    () => h(o.getInitialState())
  );
  return yr.useDebugValue(c), c;
}
const Y1 = (o) => {
  const h = B1(o), c = (u) => G1(h, u);
  return Object.assign(c, h), c;
}, Dr = ((o) => Y1), Ds = Dr()(() => ({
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
let Kg = { fr: {}, en: {} };
function Eg(o) {
  Kg = o.messages, Ds.setState({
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
  return Kg;
}
function jr(o) {
  return Ds(o);
}
function Ii(o) {
  return Ds(o);
}
function Q1() {
  const o = Ds((h) => h.settings);
  if (!o)
    throw new Error("Contexte de réglages du plugin manquant.");
  return o;
}
function xl() {
  return _1();
}
function Le(o) {
  return typeof o == "string" ? o : o instanceof Error ? o.message : String(o);
}
const X1 = 100;
function Z1(o, h, c, u) {
  const [d, m] = X.useState(0);
  return X.useLayoutEffect(() => {
    if (!c) return;
    function v() {
      const O = o.current, C = h.current;
      if (!O || !C) return;
      const z = Math.max(
        0,
        Math.round(
          C.getBoundingClientRect().top - O.getBoundingClientRect().top + O.scrollTop
        )
      );
      m((p) => p === z ? p : z);
    }
    v();
    const _ = typeof ResizeObserver < "u" ? new ResizeObserver(v) : null;
    return o.current && (_ == null || _.observe(o.current)), h.current && (_ == null || _.observe(h.current)), window.addEventListener("resize", v), () => {
      _ == null || _.disconnect(), window.removeEventListener("resize", v);
    };
  }, [c, o, h, u]), c ? d : 0;
}
const Cs = [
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
function kn(o, h) {
  return h.filter((c) => {
    const u = c.provider.baseUrl.toLowerCase(), d = c.provider.id.toLowerCase() === "openrouter" || u.includes("openrouter.ai");
    return o === "openrouter" ? c.provider.protocol === "openai" && d : o === "openai" ? c.provider.protocol === "openai" && !d : o === "gemini" ? c.provider.protocol === "google" : !1;
  });
}
const xg = 256, Tg = 2048, Er = 64, zg = [512, 768, 1024, 1280, 1536];
function Tl(o) {
  return Cs.find((h) => h.id === o) ?? Cs[0];
}
function Ql(o) {
  return Tl(o).cloud;
}
function Og(o) {
  if (!Number.isFinite(o)) return 1024;
  const h = Math.min(Tg, Math.max(xg, Math.round(o))), c = Math.round((h + Er / 2) / Er) * Er;
  return Math.min(Tg, Math.max(xg, c));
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
  return !h || h === "all" ? o : o.filter((c) => c.provider === h);
}
function Ar(o, h) {
  let c = "", u = !1;
  const d = o.normalize("NFD").replace(/[\u0300-\u036f]/g, "");
  for (const v of d)
    /^[A-Za-z0-9]$/.test(v) ? (c += v.toLowerCase(), u = !1) : !u && c.length > 0 && (c += "-", u = !0);
  return c.replace(/^-+|-+$/g, "").slice(0, 48).replace(/-+$/g, "") || h;
}
function Jg(o) {
  return Ar(o, "image");
}
function I1(o, h, c = !1) {
  const u = h === "jpeg" ? "jpg" : "png", d = Ar(o.platform ?? "generic", "generic"), m = Ar(o.presetId ?? "generic", "generic"), v = o.prompt.trim() ? o.prompt : o.promptUsed ?? "", _ = Jg(v);
  return `${d}-${m}-${_}${c ? "-guides" : ""}.${u}`;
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
  const [o, h] = X.useState(W1), [c, u] = X.useState(() => !xl()), [d, m] = X.useState([]), [v, _] = X.useState([]), [O, C] = X.useState(() => xl()), [z, p] = X.useState(null), [D, Y] = X.useState(null), q = X.useRef(0), B = X.useRef(Promise.resolve()), R = X.useRef(!1);
  X.useEffect(() => {
    if (!xl()) return;
    let ft = !1;
    return (async () => {
      try {
        const [Z, et] = await Promise.all([
          Jt("get_settings").catch(() => null),
          Jt("list_providers").catch(() => null)
        ]);
        if (ft) return;
        const L = Z && typeof Z == "object" ? Z : {}, I = Tl(L["images.provider"] ?? "comfyui"), lt = Array.isArray(et) ? et : [];
        let gt = typeof L["images.providerId"] == "string" ? L["images.providerId"] : "";
        if (Ql(I.id) && !gt.trim()) {
          const dt = kn(I.id, lt), ue = dt.find((_e) => _e.provider.enabled && _e.hasKey) ?? dt[0];
          gt = (ue == null ? void 0 : ue.provider.id) ?? "", gt && Jt("set_setting", {
            key: "images.providerId",
            value: gt
          }).catch(() => {
          });
        }
        m(lt), h({
          provider: I.id,
          model: typeof L["images.model"] == "string" && L["images.model"].trim() ? L["images.model"] : I.model,
          baseUrl: typeof L["images.baseUrl"] == "string" ? L["images.baseUrl"] : "",
          providerId: gt,
          cloudEnabled: L["images.cloudEnabled"] === "true"
        });
      } finally {
        ft || u(!0);
      }
    })(), () => {
      ft = !0;
    };
  }, []);
  const J = X.useCallback((ft) => {
    const Z = async () => {
      try {
        await Promise.all(
          Object.entries(ft).map(([et, L]) => Jt("set_setting", { key: et, value: L }))
        ), R.current = !1, Y(null);
      } catch (et) {
        R.current = !0, Y(Le(et));
      }
    };
    B.current = B.current.then(Z, Z);
  }, []), M = X.useCallback(
    async (ft, Z, et) => {
      if (!xl()) return;
      if (Ql(ft) && !et.trim()) {
        q.current += 1, _([]), p(null), C(!1);
        return;
      }
      const L = ++q.current;
      C(!0), p(null);
      try {
        const I = await Jt("images_models", {
          provider: ft,
          baseUrl: Z,
          providerId: et
        });
        if (L !== q.current) return;
        const lt = Array.isArray(I == null ? void 0 : I.models) ? [...I.models] : [];
        lt.sort(
          (gt, dt) => (gt.name || gt.id).localeCompare(dt.name || dt.id, void 0, {
            sensitivity: "base"
          })
        ), _(lt), p((I == null ? void 0 : I.error) ?? null);
      } catch (I) {
        if (L !== q.current) return;
        _([]), p(Le(I));
      } finally {
        L === q.current && C(!1);
      }
    },
    []
  ), Q = o.provider, U = o.baseUrl, k = o.providerId;
  X.useEffect(() => {
    if (!c || !xl()) return;
    if (Ql(Q) && !k.trim()) {
      q.current += 1, _([]), p(null), C(!1);
      return;
    }
    C(!0), p(null);
    const ft = window.setTimeout(() => {
      M(Q, U, k);
    }, 250);
    return () => window.clearTimeout(ft);
  }, [c, Q, U, k, M]);
  const st = X.useMemo(
    () => kn(Q, d),
    [Q, d]
  ), F = X.useCallback(
    (ft) => {
      const Z = Tl(ft), et = kn(Z.id, d), L = et.find((dt) => dt.provider.enabled && dt.hasKey) ?? et[0], I = Z.cloud ? (L == null ? void 0 : L.provider.id) ?? "" : "", lt = Z.cloud ? o.cloudEnabled : !1, gt = {
        provider: Z.id,
        model: Z.model,
        baseUrl: "",
        providerId: I,
        cloudEnabled: lt
      };
      h(gt), _([]), p(null), J({
        "images.provider": Z.id,
        "images.baseUrl": "",
        "images.model": Z.model,
        "images.cloudEnabled": lt ? "true" : "false",
        "images.providerId": I
      });
    },
    [o.cloudEnabled, J, d]
  ), it = X.useCallback(
    (ft) => {
      h((Z) => ({ ...Z, model: ft })), J({ "images.model": ft });
    },
    [J]
  ), Yt = X.useCallback(
    (ft) => {
      h((Z) => ({ ...Z, providerId: ft })), _([]), p(null), J({ "images.providerId": ft });
    },
    [J]
  ), wt = X.useCallback(
    (ft) => {
      h((Z) => ({ ...Z, cloudEnabled: ft })), J({ "images.cloudEnabled": ft ? "true" : "false" });
    },
    [J]
  ), Ut = X.useCallback(async () => {
    await M(o.provider, o.baseUrl, o.providerId);
  }, [o.baseUrl, o.provider, o.providerId, M]), Nt = X.useCallback(async () => (await B.current, !R.current), []);
  return {
    config: o,
    loaded: c,
    models: v,
    modelsLoading: O,
    modelsError: z,
    configError: D,
    cloudProviders: st,
    providerInfo: Tl(o.provider),
    changeProvider: F,
    changeModel: it,
    changeCloudProvider: Yt,
    setCloudEnabled: wt,
    refreshModels: Ut,
    waitForWrites: Nt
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
], Rr = $1, P1 = [
  "instagram",
  "tiktok",
  "youtube",
  "x",
  "linkedin",
  "facebook",
  "pinterest",
  "threads",
  "generic"
], Wi = "custom", kg = "square-1024";
function $e(o) {
  return Rr.find((h) => h.id === o);
}
function Fi(o) {
  return $e(o) ?? $e(kg) ?? Rr[0];
}
function In(o) {
  const h = $e(o) ?? $e(Wi);
  return (h == null ? void 0 : h.custom_bounds) ?? { min: 128, max: 4096 };
}
function Jn(o, h = 1024, c = In(Wi)) {
  return Number.isFinite(o) ? Math.min(c.max, Math.max(c.min, Math.round(o))) : h;
}
function As(o, h = 1024, c = 1024) {
  const u = Fi(o);
  if (u.customizable) {
    const d = In(u.id);
    return {
      preset: u,
      width: Jn(h, u.width, d),
      height: Jn(c, u.height, d)
    };
  }
  return { preset: u, width: u.width, height: u.height };
}
function Ig() {
  return P1.map((o) => ({
    platform: o,
    presets: Rr.filter((h) => h.platform === o)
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
  let c;
  try {
    c = o();
  } catch {
    return;
  }
  return {
    getItem: (d) => {
      var m;
      const v = (O) => O === null ? null : JSON.parse(O, void 0), _ = (m = c.getItem(d)) != null ? m : null;
      return Ur(_) ? _.then(v) : v(_);
    },
    setItem: (d, m) => c.setItem(d, JSON.stringify(m, void 0)),
    removeItem: (d) => c.removeItem(d)
  };
}
const Ur = (o) => typeof (o == null ? void 0 : o.then) == "function", lp = (o) => ({
  then(h) {
    return h ? Hr(h)(o) : this;
  }
}), Hr = (o) => (h) => {
  try {
    const c = o(h);
    return Ur(c) ? c : lp(c);
  } catch (c) {
    return {
      then(u, d) {
        return d ? Hr(d)(c) : this;
      }
    };
  }
}, ap = (o, h) => (c, u, d) => {
  let m = {
    storage: ep(() => window.localStorage),
    partialize: (R) => R,
    version: 0,
    merge: (R, J) => ({
      ...J,
      ...R
    }),
    ...h
  }, v = !1, _ = 0;
  const O = /* @__PURE__ */ new Set(), C = /* @__PURE__ */ new Set();
  let z = m.storage;
  if (!z)
    return o(
      (...R) => {
        console.warn(
          `[zustand persist middleware] Unable to update item '${m.name}', the given storage is currently unavailable.`
        ), c(...R);
      },
      u,
      d
    );
  const p = () => {
    const R = m.partialize({ ...u() });
    return z.setItem(m.name, {
      state: R,
      version: m.version
    });
  }, D = d.setState;
  d.setState = (...R) => (D(...R), p());
  const Y = o(
    (...R) => (c(...R), p()),
    u,
    d
  );
  d.getInitialState = () => Y;
  let q;
  const B = () => {
    var R, J;
    if (!z) return;
    const M = ++_;
    v = !1, O.forEach((U) => {
      var k;
      return U((k = u()) != null ? k : Y);
    });
    const Q = ((J = m.onRehydrateStorage) == null ? void 0 : J.call(m, (R = u()) != null ? R : Y)) || void 0;
    return Hr(z.getItem.bind(z))(m.name).then((U) => {
      if (U)
        if (typeof U.version == "number" && U.version !== m.version) {
          if (m.migrate) {
            const k = m.migrate(
              U.state,
              U.version
            );
            return Ur(k) ? k.then((st) => [!0, st]) : [!0, k];
          }
          console.error(
            "State loaded from storage couldn't be migrated since no migrate function was provided"
          );
        } else
          return [!1, U.state];
      return [!1, void 0];
    }).then((U) => {
      var k;
      if (M !== _)
        return;
      const [st, F] = U;
      if (q = m.merge(
        F,
        (k = u()) != null ? k : Y
      ), c(q, !0), st)
        return p();
    }).then(() => {
      M === _ && (Q == null || Q(u(), void 0), q = u(), v = !0, C.forEach((U) => U(q)));
    }).then(
      () => {
      },
      (U) => {
        M === _ && (Q == null || Q(void 0, U));
      }
    );
  };
  return d.persist = {
    setOptions: (R) => {
      m = {
        ...m,
        ...R
      }, R.storage && (z = R.storage);
    },
    clearStorage: () => {
      ++_, z == null || z.removeItem(m.name);
    },
    getOptions: () => m,
    rehydrate: () => {
      try {
        return Promise.resolve(B());
      } catch (R) {
        return Promise.reject(R);
      }
    },
    hasHydrated: () => v,
    onHydrate: (R) => (O.add(R), () => {
      O.delete(R);
    }),
    onFinishHydration: (R) => (C.add(R), () => {
      C.delete(R);
    })
  }, m.skipHydration || B(), q || Y;
}, np = ap, ip = 3;
function up(o, h) {
  return [h, ...o.filter((c) => c !== h)].slice(0, ip);
}
const Gt = Dr()(
  np(
    (o, h) => ({
      selectedPresetId: kg,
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
      selectPreset: (c) => {
        const u = $e(c);
        u && o((d) => ({
          selectedPresetId: u.id,
          recentPresetIds: up(d.recentPresetIds, u.id),
          customWidth: u.customizable ? Jn(d.customWidth, u.width, In(u.id)) : d.customWidth,
          customHeight: u.customizable ? Jn(d.customHeight, u.height, In(u.id)) : d.customHeight
        }));
      },
      setCustomDimensions: (c, u) => {
        const d = In(Wi), m = h().selectedPresetId;
        o((v) => {
          var _;
          return {
            customWidth: Jn(c, v.customWidth, d),
            customHeight: Jn(u, v.customHeight, d),
            selectedPresetId: ((_ = $e(m)) == null ? void 0 : _.customizable) === !0 ? m : Wi
          };
        });
      },
      setAnchor: (c) => o({ anchor: c }),
      setEnrichPrompt: (c) => o({ enrichPrompt: c }),
      setShowGuides: (c) => o({ showGuides: c }),
      setExportFormat: (c) => o({ exportFormat: c }),
      setExportQuality: (c) => {
        Number.isFinite(c) && o({ exportQuality: Math.min(100, Math.max(10, Math.round(c))) });
      },
      toggleDeclinePreset: (c) => {
        const u = $e(c);
        !u || u.customizable || o((d) => {
          if (d.declinePresetIds.includes(c)) {
            const m = Object.fromEntries(
              Object.entries(d.declineStrategies).filter(([v]) => v !== c)
            );
            return {
              declinePresetIds: d.declinePresetIds.filter((v) => v !== c),
              declineStrategies: m
            };
          }
          return {
            declinePresetIds: [...d.declinePresetIds, c],
            declineStrategies: {
              ...d.declineStrategies,
              [c]: d.declineStrategies[c] ?? u.default_strategy
            }
          };
        });
      },
      setDeclineStrategy: (c, u) => {
        !$e(c) || !h().declinePresetIds.includes(c) || o((m) => ({
          declineStrategies: { ...m.declineStrategies, [c]: u }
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
), Wg = /* @__PURE__ */ new Set(["queued", "running", "interrupted"]);
function sp(o) {
  return Wg.has(o.job.status);
}
function Ng(o) {
  return [...o].sort(
    (h, c) => c.job.createdAt - h.job.createdAt || c.job.id.localeCompare(h.job.id)
  );
}
function cp(o, h, c, u) {
  return {
    job: h(o.job.status) && c === "canceled" ? { ...o.job, status: c, error: u ? null : o.job.error } : o.job,
    items: o.items.map(
      (v) => h(v.status) ? { ...v, status: c, error: null } : v
    )
  };
}
const js = Dr()((o) => ({
  jobs: [],
  setJobs: (h) => o({ jobs: Ng(h) }),
  upsertJob: (h) => o((c) => ({
    jobs: Ng([h, ...c.jobs.filter((u) => u.job.id !== h.job.id)])
  })),
  cancelJob: (h) => o((c) => ({
    jobs: c.jobs.map(
      (u) => u.job.id !== h ? u : cp(
        u,
        (d) => d !== "done" && d !== "failed",
        "canceled",
        !0
      )
    )
  })),
  markInterrupted: (h) => o((c) => ({
    jobs: c.jobs.map((u) => {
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
    jobs: h.jobs.filter((c) => Wg.has(c.job.status))
  }))
}));
function op({ t: o, disabled: h = !1 }) {
  const c = Gt((U) => U.selectedPresetId), u = Gt((U) => U.recentPresetIds), d = Gt((U) => U.customWidth), m = Gt((U) => U.customHeight), v = Gt((U) => U.selectPreset), _ = Gt((U) => U.setCustomDimensions), [O, C] = X.useState(!1), [z, p] = X.useState(""), D = Fi(c), Y = As(c, d, m), q = In(Wi), B = (U) => o(`social.platform.${U.platform}`), R = (U) => o(U.label_key), J = X.useMemo(() => {
    const U = z.trim().toLowerCase();
    return Ig().map((k) => ({
      ...k,
      presets: k.presets.filter((st) => U ? [
        tp(st),
        R(st),
        o(st.usage_key),
        B(st)
      ].join(" ").toLowerCase().includes(U) : !0)
    })).filter((k) => k.presets.length > 0);
  }, [z, o]), M = u.map((U) => Fi(U));
  function Q(U) {
    v(U.id), U.customizable || (C(!1), p(""));
  }
  return /* @__PURE__ */ f.jsxs("div", { className: "preset-picker", children: [
    /* @__PURE__ */ f.jsxs(
      "button",
      {
        type: "button",
        className: "preset-trigger",
        "aria-haspopup": "dialog",
        "aria-expanded": O,
        disabled: h,
        title: `${B(D)} · ${R(D)} · ${Y.width}×${Y.height}`,
        onClick: () => C((U) => !U),
        children: [
          /* @__PURE__ */ f.jsxs("span", { className: "sr-only", children: [
            o("images.presetChoose"),
            " "
          ] }),
          /* @__PURE__ */ f.jsx("span", { className: "preset-trigger-ratio", children: D.ratio }),
          /* @__PURE__ */ f.jsxs("span", { className: "preset-trigger-main", children: [
            B(D),
            " · ",
            R(D)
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
    O && /* @__PURE__ */ f.jsxs("div", { className: "preset-panel", role: "dialog", "aria-label": o("images.presetDialog"), children: [
      /* @__PURE__ */ f.jsxs("div", { className: "preset-panel-head", children: [
        /* @__PURE__ */ f.jsxs("label", { className: "preset-search", children: [
          /* @__PURE__ */ f.jsx(w1, { size: 14, strokeWidth: 1.6, "aria-hidden": "true" }),
          /* @__PURE__ */ f.jsx(
            "input",
            {
              value: z,
              onChange: (U) => p(U.target.value),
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
              C(!1), p("");
            },
            children: /* @__PURE__ */ f.jsx(Cr, { size: 14, strokeWidth: 1.6 })
          }
        )
      ] }),
      M.length > 0 && /* @__PURE__ */ f.jsxs("div", { className: "preset-section", children: [
        /* @__PURE__ */ f.jsx("p", { className: "preset-section-title", children: o("images.presetRecent") }),
        /* @__PURE__ */ f.jsx("div", { className: "preset-recent-row", children: M.map((U) => {
          const k = As(U.id, d, m);
          return /* @__PURE__ */ f.jsxs(
            "button",
            {
              type: "button",
              className: `preset-chip ${U.id === c ? "is-selected" : ""}`,
              onClick: () => Q(U),
              "aria-pressed": U.id === c,
              children: [
                B(U),
                " · ",
                R(U),
                /* @__PURE__ */ f.jsxs("span", { children: [
                  k.width,
                  "×",
                  k.height
                ] })
              ]
            },
            U.id
          );
        }) })
      ] }),
      /* @__PURE__ */ f.jsx("div", { className: "preset-groups", children: J.length === 0 ? /* @__PURE__ */ f.jsx("p", { className: "preset-empty", children: o("images.presetNoResults") }) : J.map((U) => /* @__PURE__ */ f.jsxs("div", { className: "preset-group", children: [
        /* @__PURE__ */ f.jsx("p", { className: "preset-section-title", children: o(`social.platform.${U.platform}`) }),
        /* @__PURE__ */ f.jsx("div", { className: "preset-grid", children: U.presets.map((k) => {
          const st = As(k.id, d, m), F = k.id === c;
          return /* @__PURE__ */ f.jsxs(
            "button",
            {
              type: "button",
              className: `preset-option ${F ? "is-selected" : ""}`,
              "aria-pressed": F,
              onClick: () => Q(k),
              children: [
                /* @__PURE__ */ f.jsxs("span", { className: "preset-option-head", children: [
                  /* @__PURE__ */ f.jsx("strong", { children: R(k) }),
                  F && /* @__PURE__ */ f.jsx(U1, { size: 13, strokeWidth: 2, "aria-hidden": "true" })
                ] }),
                /* @__PURE__ */ f.jsxs("span", { className: "preset-option-meta", children: [
                  st.width,
                  "×",
                  st.height,
                  " · ",
                  k.ratio
                ] }),
                /* @__PURE__ */ f.jsx("span", { className: "preset-option-usage", children: o(k.usage_key) }),
                k.safe_area && /* @__PURE__ */ f.jsx("span", { className: "preset-option-safe", children: o("images.presetSafeArea") })
              ]
            },
            k.id
          );
        }) })
      ] }, U.platform)) }),
      D.customizable && /* @__PURE__ */ f.jsxs("div", { className: "preset-custom", children: [
        /* @__PURE__ */ f.jsxs("label", { children: [
          /* @__PURE__ */ f.jsx("span", { children: o("images.presetCustomWidth") }),
          /* @__PURE__ */ f.jsx(
            "input",
            {
              type: "number",
              min: q.min,
              max: q.max,
              value: d,
              "aria-label": o("images.presetCustomWidth"),
              onChange: (U) => _(Number(U.target.value), m)
            }
          )
        ] }),
        /* @__PURE__ */ f.jsxs("label", { children: [
          /* @__PURE__ */ f.jsx("span", { children: o("images.presetCustomHeight") }),
          /* @__PURE__ */ f.jsx(
            "input",
            {
              type: "number",
              min: q.min,
              max: q.max,
              value: m,
              "aria-label": o("images.presetCustomHeight"),
              onChange: (U) => _(d, Number(U.target.value))
            }
          )
        ] }),
        /* @__PURE__ */ f.jsxs("span", { className: "preset-custom-hint", children: [
          q.min,
          "–",
          q.max,
          " px"
        ] })
      ] })
    ] })
  ] });
}
function jg(o, h) {
  const c = o.trim();
  return c ? c.length > 54 ? `${c.slice(0, 51)}…` : c : h;
}
function rp({
  t: o,
  open: h,
  gallery: c,
  sourceImage: u,
  composerPrompt: d,
  onClose: m,
  onStarted: v
}) {
  const _ = Gt((Z) => Z.declinePresetIds), O = Gt((Z) => Z.declineStrategies), C = Gt((Z) => Z.anchor), z = Gt((Z) => Z.toggleDeclinePreset), p = Gt((Z) => Z.setDeclineStrategy), D = Ii((Z) => Z.selectedProviderId), Y = Ii((Z) => Z.selectedModel), [q, B] = X.useState(""), [R, J] = X.useState(!1), [M, Q] = X.useState(null), U = X.useMemo(() => !u || c.some((Z) => Z.id === u.id) ? c : [u, ...c], [c, u]);
  X.useEffect(() => {
    h && (B((u == null ? void 0 : u.id) ?? ""), Q(null));
  }, [h, u == null ? void 0 : u.id]);
  const k = U.find((Z) => Z.id === q) ?? null, st = k ? k.promptUsed || k.prompt : d.trim(), F = X.useMemo(
    () => Ig().map((Z) => ({
      ...Z,
      presets: Z.presets.filter((et) => !et.customizable)
    })).filter((Z) => Z.presets.length > 0),
    []
  );
  if (!h) return null;
  const it = (Z) => o(`social.platform.${Z.platform}`), Yt = (Z) => o(Z.label_key), wt = _.map((Z) => Fi(Z)), Ut = !k && wt.some(
    (Z) => (O[Z.id] ?? Z.default_strategy) === "derive"
  ), Nt = wt.length > 0 && !Ut && !R;
  async function ft() {
    if (Nt) {
      J(!0), Q(null);
      try {
        const Z = await Jt("images_decline", {
          sourceImageId: (k == null ? void 0 : k.id) ?? null,
          prompt: st,
          items: wt.map((et) => ({
            presetId: et.id,
            strategy: O[et.id] ?? et.default_strategy,
            anchor: C
          })),
          chatProviderId: D ?? "ollama-local",
          chatModel: Y ?? ""
        });
        v(Z), m();
      } catch (Z) {
        Q(Le(Z));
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
            /* @__PURE__ */ f.jsx("span", { className: "modal-icon", children: /* @__PURE__ */ f.jsx(ki, { size: 18, strokeWidth: 1.5 }) }),
            /* @__PURE__ */ f.jsx("h2", { children: o("images.declineTitle") })
          ] }),
          /* @__PURE__ */ f.jsx(
            "button",
            {
              type: "button",
              className: "icon-button",
              onClick: m,
              "aria-label": o("common.close"),
              children: /* @__PURE__ */ f.jsx(Cr, { size: 16, strokeWidth: 1.6 })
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
                value: q,
                onChange: (Z) => B(Z.target.value),
                "aria-label": o("images.declineSource"),
                disabled: R,
                children: [
                  /* @__PURE__ */ f.jsx("option", { value: "", children: o("images.declineNoSource") }),
                  U.map((Z) => /* @__PURE__ */ f.jsx("option", { value: Z.id, children: jg(Z.prompt, Z.id.slice(0, 8)) }, Z.id))
                ]
              }
            )
          ] }),
          /* @__PURE__ */ f.jsx("p", { className: "decline-source-preview", children: k ? jg(st, o("images.noPrompt")) : d.trim() || o("images.declineComposerEmpty") }),
          /* @__PURE__ */ f.jsx("div", { className: "decline-groups", children: F.map((Z) => /* @__PURE__ */ f.jsxs("fieldset", { className: "decline-group", children: [
            /* @__PURE__ */ f.jsx("legend", { children: o(`social.platform.${Z.platform}`) }),
            /* @__PURE__ */ f.jsx("div", { className: "decline-grid", children: Z.presets.map((et) => {
              const L = _.includes(et.id), I = O[et.id] ?? et.default_strategy;
              return /* @__PURE__ */ f.jsxs(
                "div",
                {
                  className: `decline-option ${L ? "is-checked" : ""}`,
                  children: [
                    /* @__PURE__ */ f.jsxs("div", { className: "decline-option-label", children: [
                      /* @__PURE__ */ f.jsx(
                        "input",
                        {
                          id: `decline-${et.id}`,
                          type: "checkbox",
                          checked: L,
                          onChange: () => z(et.id),
                          disabled: R,
                          "aria-label": `${Yt(et)} ${et.width}×${et.height}`
                        }
                      ),
                      /* @__PURE__ */ f.jsxs("span", { children: [
                        /* @__PURE__ */ f.jsx("strong", { children: Yt(et) }),
                        /* @__PURE__ */ f.jsxs("small", { children: [
                          et.width,
                          "×",
                          et.height
                        ] })
                      ] })
                    ] }),
                    L && /* @__PURE__ */ f.jsxs(
                      "select",
                      {
                        value: I,
                        onChange: (lt) => p(et.id, lt.target.value),
                        "aria-label": `${o("images.declineStrategy")} ${it(et)} ${Yt(et)}`,
                        disabled: R,
                        children: [
                          /* @__PURE__ */ f.jsx("option", { value: "derive", children: o("images.strategy.derive") }),
                          /* @__PURE__ */ f.jsx("option", { value: "regenerate", children: o("images.strategy.regenerate") })
                        ]
                      }
                    )
                  ]
                },
                et.id
              );
            }) })
          ] }, Z.platform)) }),
          Ut && /* @__PURE__ */ f.jsx("p", { className: "decline-warning", role: "status", children: o("images.declineNeedSource") }),
          wt.length === 0 && /* @__PURE__ */ f.jsx("p", { className: "decline-hint", children: o("images.declineEmpty") }),
          M && /* @__PURE__ */ f.jsx("p", { className: "gallery-error", role: "alert", children: M })
        ] }),
        /* @__PURE__ */ f.jsxs("footer", { className: "modal-body gallery-detail-actions", children: [
          /* @__PURE__ */ f.jsx("button", { type: "button", className: "cta-button cta-ghost", onClick: m, disabled: R, children: o("common.cancel") }),
          /* @__PURE__ */ f.jsxs(
            "button",
            {
              type: "button",
              className: "cta-button cta-primary",
              onClick: () => void ft(),
              disabled: !Nt,
              children: [
                /* @__PURE__ */ f.jsx(ki, { size: 14, strokeWidth: 1.6 }),
                o("images.declineSubmit")
              ]
            }
          )
        ] })
      ] })
    }
  );
}
function Fg(o, h, c) {
  var m, v;
  const u = V1();
  let d = ((m = u[o]) == null ? void 0 : m[h]) ?? ((v = u.fr) == null ? void 0 : v[h]) ?? h;
  if (c)
    for (const [_, O] of Object.entries(c))
      d = d.replaceAll(`{${_}}`, String(O));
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
  const c = Array.from(h.querySelectorAll(fp)).filter(
    (v) => !v.hasAttribute("disabled") && v.getAttribute("aria-hidden") !== "true" && v.tabIndex >= 0
  );
  if (c.length === 0) {
    o.preventDefault();
    return;
  }
  const u = c[0], d = c[c.length - 1], m = document.activeElement;
  if (!h.contains(m)) {
    o.preventDefault(), (o.shiftKey ? d : u).focus();
    return;
  }
  o.shiftKey && m === u ? (o.preventDefault(), d.focus()) : !o.shiftKey && m === d && (o.preventDefault(), u.focus());
}
function hp({
  open: o,
  title: h,
  message: c,
  confirmLabel: u,
  onConfirm: d,
  onCancel: m
}) {
  const v = jr((z) => z.locale), _ = X.useRef(null), O = X.useRef(null), C = X.useRef(null);
  return X.useEffect(() => {
    var p;
    if (!o) return;
    C.current = document.activeElement, (p = _.current) == null || p.focus();
    const z = (D) => {
      D.key === "Escape" && m();
    };
    return window.addEventListener("keydown", z), () => {
      window.removeEventListener("keydown", z);
      const D = C.current;
      D != null && D.isConnected && D.focus();
    };
  }, [o, m]), o ? /* @__PURE__ */ f.jsx(
    "div",
    {
      className: "modal-backdrop",
      role: "presentation",
      onClick: (z) => {
        z.target === z.currentTarget && m();
      },
      children: /* @__PURE__ */ f.jsxs(
        "div",
        {
          ref: O,
          onKeyDownCapture: (z) => dp(z, O.current),
          className: "modal modal--small",
          role: "alertdialog",
          "aria-modal": "true",
          "aria-labelledby": "confirm-title",
          "aria-describedby": "confirm-message",
          children: [
            /* @__PURE__ */ f.jsx("header", { className: "modal-header", children: /* @__PURE__ */ f.jsxs("div", { className: "modal-title", children: [
              /* @__PURE__ */ f.jsx("span", { className: "modal-icon modal-icon--danger", children: /* @__PURE__ */ f.jsx(Nr, { size: 18, strokeWidth: 1.5 }) }),
              /* @__PURE__ */ f.jsx("h2", { id: "confirm-title", children: h })
            ] }) }),
            /* @__PURE__ */ f.jsxs("div", { className: "modal-body", children: [
              /* @__PURE__ */ f.jsx("p", { className: "modal-text", id: "confirm-message", children: c }),
              /* @__PURE__ */ f.jsxs("div", { className: "modal-actions", children: [
                /* @__PURE__ */ f.jsx("button", { ref: _, type: "button", className: "cta-button", onClick: m, children: Fg(v, "common.cancel") }),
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
  var za;
  const o = jr((y) => y.locale), h = jr((y) => y.setView), c = Ii((y) => y.attachFile), u = X.useCallback(
    (y, V) => Fg(o, y, V),
    [o]
  ), [d, m] = X.useState([]), [v, _] = X.useState([]), [O, C] = X.useState("all"), [z, p] = X.useState(!0), [D, Y] = X.useState(!1), [q, B] = X.useState(null), [R, J] = X.useState(null), [M, Q] = X.useState(""), U = Gt((y) => y.selectedPresetId), k = Gt((y) => y.customWidth), st = Gt((y) => y.customHeight), F = Gt((y) => y.anchor), it = Gt((y) => y.enrichPrompt), Yt = Gt((y) => y.setAnchor), wt = Gt((y) => y.setEnrichPrompt), Ut = Gt((y) => y.showGuides), Nt = Gt((y) => y.exportFormat), ft = Gt((y) => y.exportQuality), Z = Gt((y) => y.setShowGuides), et = Gt((y) => y.setExportFormat), L = Gt((y) => y.setExportQuality), I = Gt((y) => y.clearDecline), lt = js((y) => y.jobs), gt = js((y) => y.setJobs), dt = js((y) => y.upsertJob), ue = js((y) => y.cancelJob), _e = Ii((y) => y.selectedProviderId), zl = Ii((y) => y.selectedModel), {
    config: S,
    loaded: G,
    models: at,
    modelsLoading: nt,
    modelsError: pt,
    configError: Tt,
    cloudProviders: zt,
    providerInfo: P,
    changeProvider: ot,
    changeModel: Pe,
    changeCloudProvider: Wn,
    setCloudEnabled: Xl,
    refreshModels: Ge,
    waitForWrites: $t
  } = F1(), vt = Fi(U), ee = As(U, k, st), [tl, Ye] = X.useState(null), [xt, Zl] = X.useState(null), [Kl, ka] = X.useState(!1), [Ia, Fn] = X.useState(null), [$i, ol] = X.useState({}), Me = X.useCallback(async () => {
    if (!xl()) {
      p(!1);
      return;
    }
    try {
      const [y, V, tt] = await Promise.all([
        Jt("images_list", { provider: null }),
        Jt("images_providers"),
        Jt("images_jobs_list").catch(() => [])
      ]);
      m(y), _(V), Array.isArray(tt) && gt(tt), B(null);
    } catch (y) {
      B(Le(y));
    } finally {
      p(!1);
    }
  }, [gt]);
  X.useEffect(() => {
    Me();
  }, [Me]), X.useEffect(() => {
    if (!R) return;
    const y = window.setTimeout(() => J(null), 5e3);
    return () => window.clearTimeout(y);
  }, [R]), X.useEffect(() => {
    if (!xl()) return;
    const y = gg(bg.imagesGenerated, () => {
      Me();
    }), V = gg(bg.imagesJob, (tt) => {
      var Ee, ll, fl;
      (Ee = tt.payload) != null && Ee.job && dt(tt.payload), (fl = (ll = tt.payload) == null ? void 0 : ll.items) != null && fl.some((qs) => qs.status === "done") && Me();
    });
    return () => {
      y.then((tt) => tt()), V.then((tt) => tt());
    };
  }, [Me, dt]);
  const el = X.useMemo(() => k1(d, O), [d, O]), Rs = X.useMemo(() => {
    const y = mp.filter((tt) => tt !== "all").filter(
      (tt) => tt !== "imported" || v.includes("imported")
    ), V = v.filter((tt) => !y.includes(tt));
    return ["all", ...y, ...V];
  }, [v]), $n = X.useMemo(() => {
    const y = at.map((V) => ({
      id: V.id,
      label: V.name && V.name !== V.id ? `${V.name} — ${V.id}` : V.id
    }));
    return S.model && !y.some((V) => V.id === S.model) && y.unshift({ id: S.model, label: S.model }), y;
  }, [at, S.model]), Wa = X.useMemo(() => {
    const y = zt.map((V) => ({
      id: V.provider.id,
      label: `${V.provider.name}${V.hasKey ? "" : " (clé absente)"}`
    }));
    return S.providerId && !y.some((V) => V.id === S.providerId) && y.unshift({ id: S.providerId, label: S.providerId }), y;
  }, [zt, S.providerId]), Fa = q ?? Tt;
  X.useEffect(() => {
    O !== "all" && !v.includes(O) && C("all");
  }, [O, v]);
  async function Pn(y) {
    if (y.preventDefault(), !(!M.trim() || D)) {
      Y(!0), B(null), J(u("images.generating"));
      try {
        if (!await $t()) return;
        let V = M.trim();
        it && (V = await Jt("images_enhance_prompt", {
          prompt: V,
          presetId: U,
          customWidth: k,
          customHeight: st,
          providerId: _e ?? "ollama-local",
          model: zl ?? ""
        }));
        const tt = await Jt("images_generate", {
          prompt: M.trim(),
          promptUsed: V,
          presetId: U,
          customWidth: k,
          customHeight: st,
          anchor: F,
          size: ee.width
        });
        J(u("images.generated", { path: tt.path })), Q(""), await Me();
      } catch (V) {
        B(Le(V)), J(null);
      } finally {
        Y(!1);
      }
    }
  }
  async function Pi(y) {
    try {
      if (!await c(y.path)) return;
      J(u("images.sentToChat")), h("chat");
    } catch (V) {
      B(Le(V));
    }
  }
  async function tu(y, V = !1) {
    try {
      const tt = I1(y, Nt, V), Ee = Nt === "jpeg" ? "jpg" : "png", ll = await vg({
        title: u(V ? "images.exportWithGuides" : "images.exportDialog"),
        defaultPath: tt,
        filters: [
          {
            name: Nt === "jpeg" ? "JPEG" : "PNG",
            extensions: [Ee]
          }
        ]
      });
      if (!ll) return;
      const fl = await Jt("images_export", {
        imageId: y.id,
        path: ll,
        format: Nt,
        quality: ft,
        guides: V
      });
      J(u("images.exported", { path: fl }));
    } catch (tt) {
      B(Le(tt));
    }
  }
  async function ve(y, V) {
    try {
      const tt = await vg({
        title: u("images.exportZipDialog"),
        defaultPath: `declinaison-${Jg(V)}.zip`,
        filters: [{ name: "ZIP", extensions: ["zip"] }]
      });
      if (!tt) return;
      const Ee = await Jt("images_export_zip", {
        groupId: y,
        path: tt,
        format: Nt,
        quality: ft,
        guides: !1
      });
      J(u("images.exportedZip", { path: Ee }));
    } catch (tt) {
      B(Le(tt));
    }
  }
  async function Us(y) {
    try {
      await Jt("images_favorite", {
        imageId: y.id,
        favorite: !y.favorite
      }), m(
        (V) => V.map(
          (tt) => tt.id === y.id ? { ...tt, favorite: !tt.favorite } : tt
        )
      );
    } catch (V) {
      B(Le(V));
    }
  }
  async function eu(y) {
    try {
      await Jt("images_delete", { imageId: y.id }), J(u("images.deleted")), m((V) => V.filter((tt) => tt.id !== y.id)), await Me();
    } catch (V) {
      B(Le(V));
    }
  }
  async function lu(y) {
    Zl(y);
  }
  function Ea(y) {
    Fn(y), Zl(null), ka(!0);
  }
  async function Hs(y) {
    try {
      ue(y), await Jt("images_job_cancel", { jobId: y });
    } catch (V) {
      B(Le(V));
    }
  }
  async function au(y) {
    try {
      await Jt("images_open", { imageId: y.id });
    } catch (V) {
      B(Le(V));
    }
  }
  function nu(y) {
    const V = y.trim();
    return V.length > 32 ? `${V.slice(0, 29)}…` : V;
  }
  function $a(y) {
    return u(`social.platform.${y}`) ?? y;
  }
  function Ol(y) {
    const V = $e(y);
    return V ? u(V.label_key) : null;
  }
  function se(y) {
    return ["comfyui", "a1111", "openai", "gemini", "openrouter", "imported"].includes(y) ? u(`images.provider.${y}`) : y;
  }
  const Ve = X.useRef(null), Pt = X.useRef(null), [xa, ws] = X.useState(3), Nl = el.length > X1;
  X.useEffect(() => {
    if (!Nl) return;
    function y() {
      const tt = Pt.current;
      if (!tt) return;
      const Ee = tt.clientWidth || 960;
      ws(Math.max(1, Math.floor((Ee + 16) / 256)));
    }
    y();
    const V = typeof ResizeObserver < "u" ? new ResizeObserver(y) : null;
    return Pt.current && (V == null || V.observe(Pt.current)), window.addEventListener("resize", y), () => {
      V == null || V.disconnect(), window.removeEventListener("resize", y);
    };
  }, [Nl]);
  const Jl = X.useMemo(() => {
    const y = [];
    for (let V = 0; V < el.length; V += xa)
      y.push(el.slice(V, V + xa));
    return y;
  }, [el, xa]), Ta = Z1(
    Ve,
    Pt,
    Nl,
    `${el.length}:${xa}`
  ), kl = S1({
    enabled: Nl,
    count: Jl.length,
    getScrollElement: () => Ve.current,
    estimateSize: () => 330,
    overscan: 4,
    scrollMargin: Ta,
    getItemKey: (y) => {
      var V;
      return ((V = Jl[y]) == null ? void 0 : V.map((tt) => tt.id).join("|")) ?? y;
    },
    initialRect: { width: 1200, height: 720 }
  });
  function rl(y) {
    return /* @__PURE__ */ f.jsxs("article", { className: "gallery-card", children: [
      /* @__PURE__ */ f.jsxs("div", { className: "gallery-thumb", children: [
        $i[y.id] ? /* @__PURE__ */ f.jsx("span", { className: "gallery-thumb-missing", "aria-hidden": "true", children: /* @__PURE__ */ f.jsx(Kn, { size: 24, strokeWidth: 1.3 }) }) : /* @__PURE__ */ f.jsx(
          "img",
          {
            src: hg(y.path),
            alt: y.prompt || u("images.noPrompt"),
            loading: "lazy",
            onError: () => ol((V) => ({
              ...V,
              [y.id]: !0
            }))
          }
        ),
        y.favorite && /* @__PURE__ */ f.jsx("span", { className: "gallery-favorite-badge", "aria-hidden": "true", children: /* @__PURE__ */ f.jsx(Sg, { size: 12, strokeWidth: 2 }) })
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
          y.presetId && /* @__PURE__ */ f.jsx("span", { className: "gallery-model", children: Ol(y.presetId) ?? y.presetId })
        ] }),
        y.groupId && /* @__PURE__ */ f.jsxs("div", { className: "gallery-group-meta", children: [
          /* @__PURE__ */ f.jsx(ki, { size: 11, strokeWidth: 1.6, "aria-hidden": "true" }),
          /* @__PURE__ */ f.jsx("span", { children: u("images.declineGroup") }),
          (() => {
            const V = y.sourceImageId ? d.find((Ee) => Ee.id === y.sourceImageId) : null;
            if (!V) return null;
            const tt = nu(V.prompt || u("images.noPrompt"));
            return /* @__PURE__ */ f.jsx("span", { className: "gallery-group-source", title: V.prompt, children: u("images.declineSourceCommon", { prompt: tt }) });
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
            onClick: () => void Pi(y),
            title: u("images.sendToChat"),
            "aria-label": u("images.sendToChat"),
            children: /* @__PURE__ */ f.jsx(yg, { size: 15, strokeWidth: 1.5 })
          }
        ),
        /* @__PURE__ */ f.jsx(
          "button",
          {
            type: "button",
            className: "icon-button",
            onClick: () => void tu(y),
            title: u("images.export"),
            "aria-label": u("images.export"),
            children: /* @__PURE__ */ f.jsx(_r, { size: 15, strokeWidth: 1.5 })
          }
        ),
        /* @__PURE__ */ f.jsx(
          "button",
          {
            type: "button",
            className: `icon-button ${y.favorite ? "is-favorite" : ""}`,
            onClick: () => void Us(y),
            title: u(y.favorite ? "images.unfavorite" : "images.favorite"),
            "aria-label": u(y.favorite ? "images.unfavorite" : "images.favorite"),
            children: /* @__PURE__ */ f.jsx(Sg, { size: 15, strokeWidth: 1.5 })
          }
        ),
        /* @__PURE__ */ f.jsx(
          "button",
          {
            type: "button",
            className: "icon-button",
            onClick: () => void lu(y),
            title: u("images.open"),
            "aria-label": u("images.open"),
            children: /* @__PURE__ */ f.jsx(Kn, { size: 15, strokeWidth: 1.5 })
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
            /* @__PURE__ */ f.jsx("span", { className: "gallery-title-icon", "aria-hidden": "true", children: /* @__PURE__ */ f.jsx(Kn, { size: 19, strokeWidth: 1.6 }) }),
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
                value: O,
                onChange: (y) => C(y.target.value),
                "aria-label": u("images.filterProvider"),
                children: Rs.map((y) => /* @__PURE__ */ f.jsx("option", { value: y, children: y === "all" ? u("images.filter.all") : se(y) }, y))
              }
            )
          ] }),
          /* @__PURE__ */ f.jsxs(
            "button",
            {
              type: "button",
              className: "cta-button cta-ghost gallery-refresh-button",
              onClick: () => void Me(),
              disabled: z,
              children: [
                /* @__PURE__ */ f.jsx(
                  Or,
                  {
                    size: 14,
                    strokeWidth: 1.7,
                    className: z ? "is-spinning" : void 0
                  }
                ),
                u("images.refresh")
              ]
            }
          )
        ] })
      ] }),
      Fa && /* @__PURE__ */ f.jsxs("p", { className: "gallery-error", role: "alert", children: [
        /* @__PURE__ */ f.jsx(Nr, { size: 15, strokeWidth: 1.7 }),
        Fa
      ] }),
      R && /* @__PURE__ */ f.jsx("p", { className: "gallery-notice", role: "status", children: R }),
      /* @__PURE__ */ f.jsx("section", { className: "gallery-studio", "aria-label": u("images.studioLabel"), children: /* @__PURE__ */ f.jsxs("form", { className: "gallery-studio-form", onSubmit: (y) => void Pn(y), children: [
        /* @__PURE__ */ f.jsxs("div", { className: "gallery-prompt-row", children: [
          /* @__PURE__ */ f.jsxs("div", { className: "gallery-prompt-field", children: [
            /* @__PURE__ */ f.jsx(pg, { size: 17, strokeWidth: 1.6, "aria-hidden": "true" }),
            /* @__PURE__ */ f.jsx(
              "input",
              {
                value: M,
                onChange: (y) => Q(y.target.value),
                placeholder: u("images.prompt"),
                "aria-label": u("images.promptLabel"),
                disabled: D
              }
            )
          ] }),
          /* @__PURE__ */ f.jsxs(
            "button",
            {
              type: "submit",
              className: "gallery-generate-button",
              disabled: D || !M.trim(),
              children: [
                /* @__PURE__ */ f.jsx(pg, { size: 15, strokeWidth: 1.8 }),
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
              disabled: D,
              children: [
                /* @__PURE__ */ f.jsx(ki, { size: 15, strokeWidth: 1.6 }),
                u("images.declineFor")
              ]
            }
          )
        ] }),
        /* @__PURE__ */ f.jsxs("div", { className: "gallery-studio-controls", children: [
          /* @__PURE__ */ f.jsxs("div", { className: "gallery-control gallery-control--format", children: [
            /* @__PURE__ */ f.jsx("span", { className: "gallery-control-label", children: u("images.preset") }),
            /* @__PURE__ */ f.jsx(op, { t: u, disabled: D })
          ] }),
          /* @__PURE__ */ f.jsxs("div", { className: "gallery-control gallery-control--provider", children: [
            /* @__PURE__ */ f.jsx("label", { className: "gallery-control-label", htmlFor: "gallery-image-provider", children: u("settings.images.provider") }),
            /* @__PURE__ */ f.jsx(
              "select",
              {
                id: "gallery-image-provider",
                className: "gallery-select",
                value: S.provider,
                onChange: (y) => ot(y.target.value),
                disabled: D || !G,
                children: Cs.map((y) => /* @__PURE__ */ f.jsx("option", { value: y.id, children: u(`images.provider.${y.id}`) }, y.id))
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
                  disabled: D || !G || $n.length === 0,
                  children: $n.map((y) => /* @__PURE__ */ f.jsx("option", { value: y.id, children: y.label }, y.id))
                }
              ),
              /* @__PURE__ */ f.jsx(
                "button",
                {
                  type: "button",
                  className: "icon-button gallery-model-refresh",
                  onClick: () => void Ge(),
                  disabled: nt,
                  title: u("settings.images.modelsRefresh"),
                  "aria-label": u("settings.images.modelsRefresh"),
                  children: /* @__PURE__ */ f.jsx(
                    Or,
                    {
                      size: 14,
                      strokeWidth: 1.7,
                      className: nt ? "is-spinning" : void 0
                    }
                  )
                }
              )
            ] }),
            /* @__PURE__ */ f.jsx(
              "span",
              {
                className: `gallery-control-status ${pt ? "is-error" : ""}`,
                role: "status",
                children: !G || nt ? u("settings.images.modelsLoading") : pt ? u("settings.images.modelsError", { error: pt }) : at.length > 0 ? u("settings.images.modelsFound", { count: at.length }) : u("images.noModels")
              }
            )
          ] }),
          P.cloud && /* @__PURE__ */ f.jsxs("div", { className: "gallery-control gallery-control--cloud", children: [
            /* @__PURE__ */ f.jsx("label", { className: "gallery-control-label", htmlFor: "gallery-cloud-provider", children: u("images.cloudProvider") }),
            /* @__PURE__ */ f.jsxs(
              "select",
              {
                id: "gallery-cloud-provider",
                className: "gallery-select",
                value: S.providerId,
                onChange: (y) => Wn(y.target.value),
                disabled: D || !G,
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
        P.cloud && !S.cloudEnabled && /* @__PURE__ */ f.jsxs("p", { className: "gallery-cloud-warning", role: "status", children: [
          /* @__PURE__ */ f.jsx(Nr, { size: 14, strokeWidth: 1.7, "aria-hidden": "true" }),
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
                  /* @__PURE__ */ f.jsx("span", { children: vt.ratio }),
                  Ut && vt.safe_area && /* @__PURE__ */ f.jsx(
                    "span",
                    {
                      className: "gallery-safe-guide gallery-safe-guide--preview",
                      "aria-hidden": "true",
                      style: {
                        left: `${vt.safe_area.x / vt.width * 100}%`,
                        top: `${vt.safe_area.y / vt.height * 100}%`,
                        width: `${vt.safe_area.width / vt.width * 100}%`,
                        height: `${vt.safe_area.height / vt.height * 100}%`
                      }
                    }
                  )
                ]
              }
            ),
            /* @__PURE__ */ f.jsxs("div", { className: "gallery-format-text", children: [
              /* @__PURE__ */ f.jsxs("strong", { children: [
                u(`social.platform.${vt.platform}`),
                " ·",
                " ",
                u(vt.label_key)
              ] }),
              /* @__PURE__ */ f.jsxs("span", { children: [
                ee.width,
                "×",
                ee.height,
                " · ",
                vt.ratio,
                " ·",
                " ",
                u(vt.usage_key)
              ] })
            ] })
          ] }),
          /* @__PURE__ */ f.jsxs("div", { className: "gallery-studio-options", children: [
            P.cloud && /* @__PURE__ */ f.jsxs("label", { className: "gallery-inline-check", title: u("settings.images.cloudHint"), children: [
              /* @__PURE__ */ f.jsx(
                "input",
                {
                  type: "checkbox",
                  checked: S.cloudEnabled,
                  onChange: (y) => Xl(y.target.checked),
                  disabled: D
                }
              ),
              /* @__PURE__ */ f.jsx("span", { children: u("images.cloudAuthorized") })
            ] }),
            /* @__PURE__ */ f.jsxs("label", { className: "gallery-inline-control", title: u("images.anchor"), children: [
              /* @__PURE__ */ f.jsx("span", { children: u("images.anchor") }),
              /* @__PURE__ */ f.jsxs(
                "select",
                {
                  value: F,
                  onChange: (y) => Yt(y.target.value),
                  disabled: D,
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
                  checked: it,
                  onChange: (y) => wt(y.target.checked),
                  disabled: D
                }
              ),
              /* @__PURE__ */ f.jsx("span", { children: u("images.adaptNetwork") })
            ] }),
            /* @__PURE__ */ f.jsxs("label", { className: "gallery-inline-check", title: u("images.showGuides"), children: [
              /* @__PURE__ */ f.jsx(
                "input",
                {
                  type: "checkbox",
                  checked: Ut,
                  onChange: (y) => Z(y.target.checked),
                  disabled: D
                }
              ),
              /* @__PURE__ */ f.jsx("span", { children: u("images.showGuides") })
            ] }),
            /* @__PURE__ */ f.jsxs("label", { className: "gallery-inline-control", title: u("images.exportFormat"), children: [
              /* @__PURE__ */ f.jsx("span", { children: u("images.exportFormat") }),
              /* @__PURE__ */ f.jsxs(
                "select",
                {
                  value: Nt,
                  onChange: (y) => et(y.target.value),
                  "aria-label": u("images.exportFormat"),
                  children: [
                    /* @__PURE__ */ f.jsx("option", { value: "png", children: u("images.exportFormat.png") }),
                    /* @__PURE__ */ f.jsx("option", { value: "jpeg", children: u("images.exportFormat.jpeg") })
                  ]
                }
              )
            ] }),
            Nt === "jpeg" && /* @__PURE__ */ f.jsxs("label", { className: "gallery-inline-control", title: u("images.exportQuality"), children: [
              /* @__PURE__ */ f.jsx("span", { children: u("images.exportQuality") }),
              /* @__PURE__ */ f.jsx(
                "input",
                {
                  type: "number",
                  min: 10,
                  max: 100,
                  value: ft,
                  onChange: (y) => L(Number(y.target.value)),
                  "aria-label": u("images.exportQuality"),
                  className: "gallery-quality-input"
                }
              )
            ] })
          ] })
        ] })
      ] }) }),
      lt.length > 0 && /* @__PURE__ */ f.jsxs("section", { className: "gallery-jobs", "aria-label": u("images.jobsTitle"), children: [
        /* @__PURE__ */ f.jsx("h3", { className: "gallery-jobs-title", children: u("images.jobsTitle") }),
        lt.slice(0, 4).map((y) => {
          const V = sp(y);
          return /* @__PURE__ */ f.jsxs("div", { className: "gallery-job", children: [
            /* @__PURE__ */ f.jsxs("div", { className: "gallery-job-head", children: [
              /* @__PURE__ */ f.jsx("strong", { title: y.job.prompt, children: nu(y.job.prompt || u("images.noPrompt")) }),
              /* @__PURE__ */ f.jsx("span", { className: `gallery-job-status is-${y.job.status}`, children: u(`images.jobStatus.${y.job.status}`) }),
              /* @__PURE__ */ f.jsx("span", { className: "gallery-job-progress", children: u("images.jobProgress", {
                completed: y.job.completed,
                total: y.job.total
              }) }),
              y.items.some((tt) => tt.status === "done") && /* @__PURE__ */ f.jsx(
                "button",
                {
                  type: "button",
                  className: "icon-button",
                  onClick: () => void ve(y.job.groupId, y.job.prompt),
                  title: u("images.exportZip"),
                  "aria-label": u("images.exportZip"),
                  children: /* @__PURE__ */ f.jsx(_r, { size: 14, strokeWidth: 1.6 })
                }
              ),
              V && /* @__PURE__ */ f.jsx(
                "button",
                {
                  type: "button",
                  className: "icon-button",
                  onClick: () => void Hs(y.job.id),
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
            /* @__PURE__ */ f.jsx("ul", { className: "gallery-job-items", children: y.items.map((tt) => {
              const ll = $e(tt.presetId) ? u("images.jobItemLabel", {
                platform: $a(tt.platform),
                preset: Ol(tt.presetId) ?? tt.presetId,
                width: tt.width,
                height: tt.height
              }) : u("images.jobItemLabel", {
                platform: $a(tt.platform),
                preset: tt.presetId,
                width: tt.width,
                height: tt.height
              });
              return /* @__PURE__ */ f.jsxs("li", { className: `is-${tt.status}`, children: [
                /* @__PURE__ */ f.jsx("span", { children: ll }),
                /* @__PURE__ */ f.jsxs("span", { children: [
                  u(`images.jobStatus.${tt.status}`),
                  tt.error ? ` — ${tt.error}` : ""
                ] })
              ] }, tt.id);
            }) })
          ] }, y.job.id);
        })
      ] }),
      /* @__PURE__ */ f.jsx(
        "section",
        {
          ref: Pt,
          className: `gallery-grid ${Nl ? "gallery-grid--virtual" : ""}`,
          style: Nl ? { height: kl.getTotalSize() } : void 0,
          "aria-label": u("images.title"),
          children: z ? /* @__PURE__ */ f.jsx("p", { className: "gallery-empty", children: u("images.loading") }) : el.length === 0 ? /* @__PURE__ */ f.jsxs("div", { className: "gallery-empty-state", children: [
            /* @__PURE__ */ f.jsx(Kn, { size: 28, strokeWidth: 1.3 }),
            /* @__PURE__ */ f.jsx("p", { children: u("images.empty") }),
            /* @__PURE__ */ f.jsx("p", { className: "gallery-empty-hint", children: u("images.emptyHint") })
          ] }) : Nl ? kl.getVirtualItems().map((y) => {
            const V = Jl[y.index];
            return V ? /* @__PURE__ */ f.jsx(
              "div",
              {
                className: "gallery-row",
                "data-index": y.index,
                ref: kl.measureElement,
                style: {
                  gridTemplateColumns: `repeat(${xa}, minmax(0, 1fr))`,
                  transform: `translateY(${y.start - Ta}px)`
                },
                children: V.map((tt) => rl(tt))
              },
              y.key
            ) : null;
          }) : el.map((y) => rl(y))
        }
      )
    ] }),
    xt && /* @__PURE__ */ f.jsx(
      "div",
      {
        className: "modal-backdrop",
        role: "dialog",
        "aria-modal": "true",
        "aria-label": u("images.detailTitle"),
        children: /* @__PURE__ */ f.jsxs("div", { className: "modal gallery-detail-modal", children: [
          /* @__PURE__ */ f.jsxs("header", { className: "modal-header", children: [
            /* @__PURE__ */ f.jsxs("div", { className: "modal-title", children: [
              /* @__PURE__ */ f.jsx("span", { className: "modal-icon", children: /* @__PURE__ */ f.jsx(Kn, { size: 18, strokeWidth: 1.5 }) }),
              /* @__PURE__ */ f.jsx("h2", { children: u("images.detailTitle") })
            ] }),
            /* @__PURE__ */ f.jsx(
              "button",
              {
                type: "button",
                className: "icon-button",
                onClick: () => Zl(null),
                "aria-label": u("common.close"),
                children: /* @__PURE__ */ f.jsx(Cr, { size: 16, strokeWidth: 1.6 })
              }
            )
          ] }),
          /* @__PURE__ */ f.jsxs("div", { className: "modal-body gallery-detail-body", children: [
            /* @__PURE__ */ f.jsxs("div", { className: "gallery-detail-image-wrap", children: [
              /* @__PURE__ */ f.jsx(
                "img",
                {
                  src: hg(xt.path),
                  alt: xt.prompt || u("images.noPrompt"),
                  className: "gallery-detail-image"
                }
              ),
              Ut && (() => {
                const y = xt.presetId ? $e(xt.presetId) : void 0, V = y == null ? void 0 : y.safe_area;
                return V ? /* @__PURE__ */ f.jsx(
                  "span",
                  {
                    className: "gallery-safe-guide gallery-safe-guide--detail",
                    "aria-hidden": "true",
                    style: {
                      left: `${V.x / xt.width * 100}%`,
                      top: `${V.y / xt.height * 100}%`,
                      width: `${V.width / xt.width * 100}%`,
                      height: `${V.height / xt.height * 100}%`
                    }
                  }
                ) : null;
              })()
            ] }),
            /* @__PURE__ */ f.jsxs("dl", { className: "gallery-detail-meta", children: [
              /* @__PURE__ */ f.jsxs("div", { children: [
                /* @__PURE__ */ f.jsx("dt", { children: u("images.filter") }),
                /* @__PURE__ */ f.jsx("dd", { children: se(xt.provider) })
              ] }),
              xt.model && /* @__PURE__ */ f.jsxs("div", { children: [
                /* @__PURE__ */ f.jsx("dt", { children: u("settings.images.model") }),
                /* @__PURE__ */ f.jsx("dd", { children: xt.model })
              ] }),
              /* @__PURE__ */ f.jsxs("div", { children: [
                /* @__PURE__ */ f.jsx("dt", { children: u("images.size") }),
                /* @__PURE__ */ f.jsxs("dd", { children: [
                  xt.width,
                  " × ",
                  xt.height
                ] })
              ] }),
              xt.platform && /* @__PURE__ */ f.jsxs("div", { children: [
                /* @__PURE__ */ f.jsx("dt", { children: u("images.detailPlatform") }),
                /* @__PURE__ */ f.jsx("dd", { children: $a(xt.platform) })
              ] }),
              xt.presetId && /* @__PURE__ */ f.jsxs("div", { children: [
                /* @__PURE__ */ f.jsx("dt", { children: u("images.detailPreset") }),
                /* @__PURE__ */ f.jsx("dd", { children: Ol(xt.presetId) ?? xt.presetId })
              ] }),
              /* @__PURE__ */ f.jsxs("div", { children: [
                /* @__PURE__ */ f.jsx("dt", { children: u("images.detailPrompt") }),
                /* @__PURE__ */ f.jsx("dd", { children: xt.prompt || u("images.noPrompt") })
              ] }),
              xt.promptUsed && xt.promptUsed !== xt.prompt && /* @__PURE__ */ f.jsxs("div", { children: [
                /* @__PURE__ */ f.jsx("dt", { children: u("images.detailPromptUsed") }),
                /* @__PURE__ */ f.jsx("dd", { children: xt.promptUsed })
              ] })
            ] })
          ] }),
          /* @__PURE__ */ f.jsxs("footer", { className: "modal-body gallery-detail-actions", children: [
            /* @__PURE__ */ f.jsxs("label", { className: "gallery-inline-check", title: u("images.showGuides"), children: [
              /* @__PURE__ */ f.jsx(
                "input",
                {
                  type: "checkbox",
                  checked: Ut,
                  onChange: (y) => Z(y.target.checked),
                  "aria-label": u("images.showGuides")
                }
              ),
              /* @__PURE__ */ f.jsx("span", { children: u("images.showGuides") })
            ] }),
            xt.presetId && ((za = $e(xt.presetId)) == null ? void 0 : za.safe_area) && /* @__PURE__ */ f.jsxs(
              "button",
              {
                type: "button",
                className: "cta-button cta-ghost",
                title: u("images.exportGuidesHint"),
                onClick: () => void tu(xt, !0),
                children: [
                  /* @__PURE__ */ f.jsx(_r, { size: 14, strokeWidth: 1.5 }),
                  u("images.exportWithGuides")
                ]
              }
            ),
            /* @__PURE__ */ f.jsxs(
              "button",
              {
                type: "button",
                className: "cta-button cta-primary",
                onClick: () => Ea(xt),
                children: [
                  /* @__PURE__ */ f.jsx(ki, { size: 14, strokeWidth: 1.5 }),
                  u("images.detailDecline")
                ]
              }
            ),
            /* @__PURE__ */ f.jsxs(
              "button",
              {
                type: "button",
                className: "cta-button cta-ghost",
                onClick: () => void au(xt),
                children: [
                  /* @__PURE__ */ f.jsx(Kn, { size: 14, strokeWidth: 1.5 }),
                  u("images.openExternal")
                ]
              }
            ),
            /* @__PURE__ */ f.jsxs(
              "button",
              {
                type: "button",
                className: "cta-button cta-ghost",
                onClick: () => void Pi(xt),
                children: [
                  /* @__PURE__ */ f.jsx(yg, { size: 14, strokeWidth: 1.5 }),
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
        open: Kl,
        gallery: d,
        sourceImage: Ia,
        composerPrompt: M,
        onClose: () => ka(!1),
        onStarted: (y) => {
          dt(y), J(
            u("images.declineStarted", {
              count: y.items.length
            })
          ), I(), Me();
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
          Ye(null), y && eu(y);
        }
      }
    )
  ] });
}
function vp({
  checked: o,
  onChange: h,
  label: c,
  hint: u
}) {
  return /* @__PURE__ */ f.jsxs("label", { className: "setting-toggle", children: [
    /* @__PURE__ */ f.jsxs("span", { children: [
      /* @__PURE__ */ f.jsx("strong", { children: c }),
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
  const { setView: o, providers: h, t: c, update: u, get: d, imageProviderId: m } = Q1(), v = Tl(m), _ = d("images.baseUrl", v.baseUrl), O = d("images.providerId", ""), C = X.useMemo(
    () => kn(m, h),
    [m, h]
  ), z = C.some(
    (M) => M.provider.id === O
  ) ? O : "", [p, D] = X.useState([]), [Y, q] = X.useState(!1), [B, R] = X.useState(null), J = X.useCallback(async () => {
    if (xl()) {
      q(!0), R(null);
      try {
        const M = await Jt("images_models", {
          provider: m,
          baseUrl: _,
          providerId: O
        }), Q = Array.isArray(M == null ? void 0 : M.models) ? [...M.models] : [];
        Q.sort(
          (U, k) => (U.name || U.id).localeCompare(k.name || k.id, void 0, {
            sensitivity: "base"
          })
        ), D(Q), R((M == null ? void 0 : M.error) ?? null);
      } catch (M) {
        D([]), R(Le(M));
      } finally {
        q(!1);
      }
    }
  }, [m, _, O]);
  return X.useEffect(() => {
    if (!xl() || !Ql(m) || O.trim()) return;
    const M = kn(m, h), Q = M.find((U) => U.provider.enabled && U.hasKey) ?? M[0];
    Q && u("images.providerId", Q.provider.id);
  }, [m, O, h, u]), X.useEffect(() => {
    if (!xl()) return;
    if (Ql(m) && !O.trim()) {
      D([]), R(null);
      return;
    }
    const M = window.setTimeout(() => {
      J();
    }, 350);
    return () => window.clearTimeout(M);
  }, [m, O, _, J]), /* @__PURE__ */ f.jsxs(f.Fragment, { children: [
    /* @__PURE__ */ f.jsx("h3", { children: c("settings.section.images") }),
    /* @__PURE__ */ f.jsx("p", { className: "settings-footnote", children: c("settings.images.intro") }),
    /* @__PURE__ */ f.jsxs("div", { className: "setting-row", children: [
      /* @__PURE__ */ f.jsxs("div", { children: [
        /* @__PURE__ */ f.jsx("strong", { children: c("settings.images.provider") }),
        /* @__PURE__ */ f.jsx("p", { children: c("settings.images.providerHint") })
      ] }),
      /* @__PURE__ */ f.jsx(
        "select",
        {
          value: m,
          onChange: (M) => {
            const Q = Tl(M.target.value).id, U = Tl(Q);
            if (u("images.provider", Q), u("images.baseUrl", ""), u("images.model", U.model), u(
              "images.cloudEnabled",
              Ql(Q) ? d("images.cloudEnabled", "false") : "false"
            ), Ql(Q)) {
              const k = kn(Q, h), st = k.find((F) => F.provider.enabled && F.hasKey) ?? k[0];
              u("images.providerId", (st == null ? void 0 : st.provider.id) ?? "");
            } else
              u("images.providerId", "");
          },
          children: Cs.map((M) => /* @__PURE__ */ f.jsx("option", { value: M.id, children: c(`images.provider.${M.id}`) }, M.id))
        }
      )
    ] }),
    Ql(m) && /* @__PURE__ */ f.jsxs(f.Fragment, { children: [
      /* @__PURE__ */ f.jsx(
        vp,
        {
          checked: d("images.cloudEnabled", "false") === "true",
          onChange: (M) => u("images.cloudEnabled", M ? "true" : "false"),
          label: c("settings.images.cloud"),
          hint: c("settings.images.cloudHint")
        }
      ),
      /* @__PURE__ */ f.jsxs("div", { className: "setting-row", children: [
        /* @__PURE__ */ f.jsxs("div", { children: [
          /* @__PURE__ */ f.jsx("strong", { children: c("settings.images.providerId") }),
          /* @__PURE__ */ f.jsx("p", { children: c("settings.images.providerIdHint") })
        ] }),
        /* @__PURE__ */ f.jsxs(
          "select",
          {
            value: z,
            onChange: (M) => u("images.providerId", M.target.value),
            children: [
              /* @__PURE__ */ f.jsx("option", { value: "", children: "—" }),
              C.map((M) => /* @__PURE__ */ f.jsxs("option", { value: M.provider.id, children: [
                M.provider.name,
                M.hasKey ? "" : " (clé absente)"
              ] }, M.provider.id))
            ]
          }
        )
      ] })
    ] }),
    /* @__PURE__ */ f.jsxs("div", { className: "setting-row", children: [
      /* @__PURE__ */ f.jsxs("div", { children: [
        /* @__PURE__ */ f.jsx("strong", { children: c("settings.images.baseUrl") }),
        /* @__PURE__ */ f.jsx("p", { children: c("settings.images.baseUrlHint") })
      ] }),
      /* @__PURE__ */ f.jsx(
        "input",
        {
          type: "text",
          value: d("images.baseUrl", Tl(m).baseUrl),
          placeholder: Tl(m).baseUrl,
          onChange: (M) => u("images.baseUrl", M.target.value)
        }
      )
    ] }),
    /* @__PURE__ */ f.jsxs("div", { className: "setting-row", children: [
      /* @__PURE__ */ f.jsxs("div", { children: [
        /* @__PURE__ */ f.jsx("strong", { children: c("settings.images.model") }),
        /* @__PURE__ */ f.jsx("p", { children: c("settings.images.modelHint") })
      ] }),
      /* @__PURE__ */ f.jsxs("div", { className: "settings-images-model-field", children: [
        /* @__PURE__ */ f.jsxs("div", { className: "settings-inline-fields", children: [
          p.length > 0 ? /* @__PURE__ */ f.jsxs(
            "select",
            {
              "aria-label": c("settings.images.model"),
              value: d("images.model", v.model),
              onChange: (M) => u("images.model", M.target.value),
              children: [
                !p.some(
                  (M) => M.id === d("images.model", v.model)
                ) && d("images.model", v.model) && /* @__PURE__ */ f.jsx("option", { value: d("images.model", v.model), children: d("images.model", v.model) }),
                p.map((M) => /* @__PURE__ */ f.jsx("option", { value: M.id, children: M.name && M.name !== M.id ? `${M.name} — ${M.id}` : M.id }, M.id))
              ]
            }
          ) : /* @__PURE__ */ f.jsx(
            "input",
            {
              type: "text",
              autoComplete: "off",
              "aria-label": c("settings.images.model"),
              value: d("images.model", v.model),
              placeholder: v.model,
              onChange: (M) => u("images.model", M.target.value)
            }
          ),
          /* @__PURE__ */ f.jsx(
            "button",
            {
              type: "button",
              className: "icon-button",
              onClick: () => void J(),
              disabled: Y,
              title: c("settings.images.modelsRefresh"),
              "aria-label": c("settings.images.modelsRefresh"),
              children: /* @__PURE__ */ f.jsx(Or, { size: 14, strokeWidth: 1.6 })
            }
          )
        ] }),
        (Y || B || p.length > 0) && /* @__PURE__ */ f.jsx(
          "p",
          {
            className: `settings-images-models-status ${B ? "is-error" : ""}`,
            role: "status",
            children: Y ? c("settings.images.modelsLoading") : B ? c("settings.images.modelsError", { error: B }) : p.length > 0 ? c("settings.images.modelsFound", { count: p.length }) : null
          }
        )
      ] })
    ] }),
    /* @__PURE__ */ f.jsxs("div", { className: "setting-row", children: [
      /* @__PURE__ */ f.jsxs("div", { children: [
        /* @__PURE__ */ f.jsx("strong", { children: c("settings.images.size") }),
        /* @__PURE__ */ f.jsx("p", { children: c("settings.images.sizeHint") })
      ] }),
      /* @__PURE__ */ f.jsxs("div", { className: "settings-inline-fields", children: [
        /* @__PURE__ */ f.jsx(
          "select",
          {
            value: String(Og(Number(d("images.width", "1024")))),
            onChange: (M) => u("images.width", M.target.value),
            children: zg.map((M) => /* @__PURE__ */ f.jsx("option", { value: String(M), children: M }, M))
          }
        ),
        /* @__PURE__ */ f.jsx("span", { children: "×" }),
        /* @__PURE__ */ f.jsx(
          "select",
          {
            value: String(Og(Number(d("images.height", "1024")))),
            onChange: (M) => u("images.height", M.target.value),
            children: zg.map((M) => /* @__PURE__ */ f.jsx("option", { value: String(M), children: M }, M))
          }
        )
      ] })
    ] }),
    !Ql(m) && /* @__PURE__ */ f.jsxs(f.Fragment, { children: [
      /* @__PURE__ */ f.jsxs("div", { className: "setting-row", children: [
        /* @__PURE__ */ f.jsxs("div", { children: [
          /* @__PURE__ */ f.jsx("strong", { children: c("settings.images.steps") }),
          /* @__PURE__ */ f.jsx("p", { children: c("settings.images.stepsHint") })
        ] }),
        /* @__PURE__ */ f.jsx(
          "input",
          {
            type: "number",
            min: 1,
            max: 80,
            value: d("images.steps", "25"),
            onChange: (M) => u("images.steps", M.target.value)
          }
        )
      ] }),
      /* @__PURE__ */ f.jsxs("div", { className: "setting-row", children: [
        /* @__PURE__ */ f.jsxs("div", { children: [
          /* @__PURE__ */ f.jsx("strong", { children: c("settings.images.negative") }),
          /* @__PURE__ */ f.jsx("p", { children: c("settings.images.negativeHint") })
        ] }),
        /* @__PURE__ */ f.jsx(
          "input",
          {
            type: "text",
            value: d("images.negativePrompt", ""),
            onChange: (M) => u("images.negativePrompt", M.target.value)
          }
        )
      ] })
    ] }),
    /* @__PURE__ */ f.jsxs("div", { className: "setting-row", children: [
      /* @__PURE__ */ f.jsxs("div", { children: [
        /* @__PURE__ */ f.jsx("strong", { children: c("settings.images.timeout") }),
        /* @__PURE__ */ f.jsx("p", { children: c("settings.images.timeoutHint") })
      ] }),
      /* @__PURE__ */ f.jsx(
        "input",
        {
          type: "number",
          min: 5,
          max: 600,
          value: d("images.timeoutSec", "180"),
          onChange: (M) => u("images.timeoutSec", M.target.value)
        }
      )
    ] }),
    /* @__PURE__ */ f.jsxs("div", { className: "setting-row", children: [
      /* @__PURE__ */ f.jsxs("div", { children: [
        /* @__PURE__ */ f.jsx("strong", { children: c("images.title") }),
        /* @__PURE__ */ f.jsx("p", { children: c("images.emptyHint") })
      ] }),
      /* @__PURE__ */ f.jsx("button", { type: "button", className: "cta-button", onClick: () => o("images"), children: c("settings.images.openGallery") })
    ] }),
    /* @__PURE__ */ f.jsx("h4", { className: "settings-subtitle", children: c("settings.images.visionTitle") }),
    /* @__PURE__ */ f.jsx("p", { className: "settings-footnote", children: c("settings.images.visionProviderHint") }),
    /* @__PURE__ */ f.jsxs("div", { className: "setting-row", children: [
      /* @__PURE__ */ f.jsxs("div", { children: [
        /* @__PURE__ */ f.jsx("strong", { children: c("settings.images.visionProvider") }),
        /* @__PURE__ */ f.jsx("p", { children: c("settings.images.visionProviderHint") })
      ] }),
      /* @__PURE__ */ f.jsxs(
        "select",
        {
          value: d("vision.provider", ""),
          onChange: (M) => u("vision.provider", M.target.value),
          children: [
            /* @__PURE__ */ f.jsx("option", { value: "", children: "—" }),
            h.map((M) => /* @__PURE__ */ f.jsx("option", { value: M.provider.id, children: M.provider.name }, M.provider.id))
          ]
        }
      )
    ] }),
    /* @__PURE__ */ f.jsxs("div", { className: "setting-row", children: [
      /* @__PURE__ */ f.jsxs("div", { children: [
        /* @__PURE__ */ f.jsx("strong", { children: c("settings.images.visionModel") }),
        /* @__PURE__ */ f.jsx("p", { children: c("settings.images.visionModelHint") })
      ] }),
      /* @__PURE__ */ f.jsx(
        "input",
        {
          type: "text",
          value: d("vision.model", ""),
          placeholder: "qwen2.5-vl:7b",
          onChange: (M) => u("vision.model", M.target.value)
        }
      )
    ] })
  ] });
}
function pp(o, h) {
  Eg(h);
  const c = Zy.createRoot(o), u = (d) => {
    c.render(d.slot === "settings" ? /* @__PURE__ */ f.jsx(yp, {}) : /* @__PURE__ */ f.jsx(gp, {}));
  };
  return u(h), {
    update(d) {
      Eg(d), u(d);
    },
    unmount() {
      c.unmount();
    }
  };
}
export {
  pp as mount
};
