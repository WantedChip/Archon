import React, { useState, useMemo, useRef } from 'react';
import {
  ZoomIn,
  ZoomOut,
  Maximize2,
  Crosshair,
  Flame,
} from 'lucide-react';
import { JsonGraph, ImpactReport } from '../../services/archonEngine';

export interface GraphCanvasProps {
  graphData: JsonGraph;
  selectedNode: string | null;
  blastRadius: ImpactReport | null;
  onSelectNode: (nodeId: string | null) => void;
}

export function getLayerColor(layer?: string): string {
  if (!layer) return '#64748B'; // Unassigned Slate
  const l = layer.toLowerCase();
  if (l.includes('domain') || l.includes('core') || l.includes('kernel') || l.includes('module')) {
    return '#38BDF8'; // Domain / Core: Blue/Cyan
  }
  if (l.includes('app') || l.includes('port') || l.includes('order')) {
    return '#A855F7'; // Application / Ports: Purple
  }
  if (l.includes('infra') || l.includes('adapter') || l.includes('db')) {
    return '#FBBF24'; // Infrastructure / Adapters: Amber
  }
  if (l.includes('ui') || l.includes('present') || l.includes('shared')) {
    return '#00E599'; // UI / Presentation: Emerald
  }
  return '#64748B';
}

export const GraphCanvas: React.FC<GraphCanvasProps> = ({
  graphData,
  selectedNode,
  blastRadius,
  onSelectNode,
}) => {
  const [zoom, setZoom] = useState<number>(1);
  const [pan, setPan] = useState<{ x: number; y: number }>({ x: 0, y: 0 });
  const [isPanning, setIsPanning] = useState<boolean>(false);
  const [startPan, setStartPan] = useState<{ x: number; y: number }>({ x: 0, y: 0 });
  const svgRef = useRef<SVGSVGElement>(null);

  const { nodes, edges } = graphData;

  // Set of node IDs in the blast radius
  const impactedNodeIds = useMemo(() => {
    const set = new Set<string>();
    if (blastRadius) {
      set.add(blastRadius.target);
      for (const d of blastRadius.direct_consumers) {
        set.add(d.id);
      }
      for (const t of blastRadius.transitive_consumers) {
        set.add(t.id);
      }
    }
    return set;
  }, [blastRadius]);

  // Compute 2D node layout positions
  const nodePositions = useMemo(() => {
    const positions = new Map<string, { x: number; y: number; layer: string }>();
    if (nodes.length === 0) return positions;

    // Check if cyclic trap or non-layered layout
    const layers = Array.from(new Set(nodes.map((n) => n.layer || 'unassigned')));
    const isCircularLayout = layers.length <= 1 || nodes.length <= 3;

    if (isCircularLayout) {
      // Ring layout centered in view
      const centerX = 320;
      const centerY = 220;
      const radius = Math.min(180, Math.max(120, nodes.length * 40));
      nodes.forEach((node, index) => {
        const angle = (index / nodes.length) * 2 * Math.PI - Math.PI / 2;
        positions.set(node.id, {
          x: centerX + radius * Math.cos(angle) - 70,
          y: centerY + radius * Math.sin(angle) - 30,
          layer: node.layer || 'unassigned',
        });
      });
    } else {
      // Columnar layered architecture layout
      // Order layers: UI -> Application -> Domain -> Infrastructure
      const layerRank = (l: string): number => {
        const low = l.toLowerCase();
        if (low.includes('ui') || low.includes('present')) return 0;
        if (low.includes('app') || low.includes('port') || low.includes('billing')) return 1;
        if (low.includes('domain') || low.includes('core') || low.includes('order')) return 2;
        if (low.includes('infra') || low.includes('adapter')) return 3;
        return 4;
      };

      const sortedLayers = [...layers].sort((a, b) => layerRank(a) - layerRank(b));
      const layerColumns = new Map<string, number>();
      sortedLayers.forEach((l, idx) => layerColumns.set(l, idx));

      const layerCounts = new Map<string, number>();

      nodes.forEach((node) => {
        const layer = node.layer || 'unassigned';
        const colIdx = layerColumns.get(layer) ?? 0;
        const rowIdx = layerCounts.get(layer) ?? 0;
        layerCounts.set(layer, rowIdx + 1);

        const x = 60 + colIdx * 190;
        const y = 60 + rowIdx * 100;

        positions.set(node.id, { x, y, layer });
      });
    }

    return positions;
  }, [nodes]);

  // Pan interaction handlers
  const handleMouseDown = (e: React.MouseEvent) => {
    if (e.button === 0) {
      // Left click
      setIsPanning(true);
      setStartPan({ x: e.clientX - pan.x, y: e.clientY - pan.y });
    }
  };

  const handleMouseMove = (e: React.MouseEvent) => {
    if (isPanning) {
      setPan({
        x: e.clientX - startPan.x,
        y: e.clientY - startPan.y,
      });
    }
  };

  const handleMouseUp = () => {
    setIsPanning(false);
  };

  const handleResetView = () => {
    setZoom(1);
    setPan({ x: 0, y: 0 });
    onSelectNode(null);
  };

  return (
    <div className="flex flex-col h-full bg-[#0E1015] border border-[#1E222D] rounded-[8px] overflow-hidden shadow-tactile select-none relative">
      {/* CANVAS HUD HEADER */}
      <div className="flex items-center justify-between px-3 py-2 bg-[#08090C] border-b border-[#1E222D] text-xs font-mono">
        <div className="flex items-center gap-3">
          <span className="font-semibold text-[#F1F5F9]">DEPENDENCY GRAPH CANVAS</span>
          <span className="text-[#64748B]">•</span>
          <span className="text-[#94A3B8]">{nodes.length} nodes</span>
          <span className="text-[#64748B]">•</span>
          <span className="text-[#94A3B8]">{edges.length} edges</span>
        </div>

        {/* CONTROLS */}
        <div className="flex items-center gap-1.5">
          {selectedNode && (
            <button
              onClick={() => onSelectNode(null)}
              className="flex items-center gap-1 px-2 py-0.5 text-[11px] bg-[#FF6B35]/20 text-[#FF6B35] border border-[#FF6B35]/40 rounded hover:bg-[#FF6B35]/30 transition-colors"
              title="Clear blast-radius selection"
            >
              <Crosshair className="w-3 h-3" />
              <span>CLEAR RADAR</span>
            </button>
          )}

          <div className="flex items-center bg-[#151821] border border-[#1E222D] rounded-[4px] p-0.5">
            <button
              onClick={() => setZoom((z) => Math.min(2.5, z + 0.15))}
              className="p-1 text-[#94A3B8] hover:text-[#F1F5F9] rounded"
              title="Zoom in"
              aria-label="Zoom in"
            >
              <ZoomIn className="w-3.5 h-3.5" />
            </button>
            <button
              onClick={() => setZoom((z) => Math.max(0.4, z - 0.15))}
              className="p-1 text-[#94A3B8] hover:text-[#F1F5F9] rounded"
              title="Zoom out"
              aria-label="Zoom out"
            >
              <ZoomOut className="w-3.5 h-3.5" />
            </button>
            <button
              onClick={handleResetView}
              className="p-1 text-[#94A3B8] hover:text-[#F1F5F9] rounded"
              title="Fit view"
              aria-label="Reset zoom and view"
            >
              <Maximize2 className="w-3.5 h-3.5" />
            </button>
          </div>
        </div>
      </div>

      {/* SVG INTERACTIVE GRAPH VIEWPORT */}
      <div
        className="relative flex-1 bg-[#060709] overflow-hidden cursor-grab active:cursor-grabbing"
        onMouseDown={handleMouseDown}
        onMouseMove={handleMouseMove}
        onMouseUp={handleMouseUp}
        onMouseLeave={handleMouseUp}
      >
        <svg
          ref={svgRef}
          className="w-full h-full"
          style={{ minHeight: '380px' }}
        >
          <defs>
            {/* Standard directional arrow marker */}
            <marker
              id="arrowhead-normal"
              markerWidth="8"
              markerHeight="6"
              refX="8"
              refY="3"
              orient="auto"
            >
              <polygon points="0 0, 8 3, 0 6" fill="#94A3B8" />
            </marker>

            {/* Pulsating violation arrowhead marker */}
            <marker
              id="arrowhead-violation"
              markerWidth="10"
              markerHeight="8"
              refX="9"
              refY="4"
              orient="auto"
            >
              <polygon points="0 0, 10 4, 0 8" fill="#FF4D4D" />
            </marker>

            {/* Blast radius arrowhead marker */}
            <marker
              id="arrowhead-impact"
              markerWidth="8"
              markerHeight="6"
              refX="8"
              refY="3"
              orient="auto"
            >
              <polygon points="0 0, 8 3, 0 6" fill="#FF6B35" />
            </marker>
          </defs>

          {/* TRANSFORM GROUP (PAN & ZOOM) */}
          <g transform={`translate(${pan.x}, ${pan.y}) scale(${zoom})`}>
            {/* DEPENDENCY EDGES */}
            {edges.map((edge, idx) => {
              const srcPos = nodePositions.get(edge.source);
              const tgtPos = nodePositions.get(edge.target);
              if (!srcPos || !tgtPos) return null;

              // Card dimensions: width ~150, height ~56
              const x1 = srcPos.x + 75;
              const y1 = srcPos.y + 28;
              const x2 = tgtPos.x + 75;
              const y2 = tgtPos.y + 28;

              const isViolation = edge.is_violation;
              const isCycle = edge.is_cycle;
              const isImpactEdge =
                selectedNode &&
                impactedNodeIds.has(edge.source) &&
                impactedNodeIds.has(edge.target);

              // Quadratic curve control point
              const dx = x2 - x1;
              const dy = y2 - y1;
              const cx = (x1 + x2) / 2 - dy * 0.15;
              const cy = (y1 + y2) / 2 + dx * 0.15;

              return (
                <g key={`edge-${idx}-${edge.source}-${edge.target}`}>
                  <path
                    d={`M ${x1} ${y1} Q ${cx} ${cy} ${x2} ${y2}`}
                    fill="none"
                    stroke={
                      isViolation || isCycle
                        ? '#FF4D4D'
                        : isImpactEdge
                        ? '#FF6B35'
                        : '#2D3445'
                    }
                    strokeWidth={isViolation || isCycle ? 2.5 : isImpactEdge ? 2 : 1.5}
                    strokeDasharray={isCycle ? '5,4' : undefined}
                    markerEnd={
                      isViolation || isCycle
                        ? 'url(#arrowhead-violation)'
                        : isImpactEdge
                        ? 'url(#arrowhead-impact)'
                        : 'url(#arrowhead-normal)'
                    }
                    className={
                      isViolation || isCycle
                        ? 'animate-pulse transition-all duration-300'
                        : 'transition-all duration-200'
                    }
                  />

                  {/* Violation badge on edge midpoint */}
                  {(isViolation || isCycle) && (
                    <g transform={`translate(${cx}, ${cy})`}>
                      <rect
                        x="-38"
                        y="-10"
                        width="76"
                        height="20"
                        rx="4"
                        fill="#FF4D4D"
                        className="shadow-sm"
                      />
                      <text
                        x="0"
                        y="4"
                        fill="#FFFFFF"
                        fontSize="9"
                        fontWeight="bold"
                        fontFamily="JetBrains Mono, monospace"
                        textAnchor="middle"
                      >
                        {isViolation ? 'VIOLATION' : 'CYCLE LOOP'}
                      </text>
                    </g>
                  )}
                </g>
              );
            })}

            {/* NODES */}
            {nodes.map((node) => {
              const pos = nodePositions.get(node.id);
              if (!pos) return null;

              const isSelected = selectedNode === node.id;
              const isImpacted = impactedNodeIds.has(node.id);
              const layerColor = getLayerColor(node.layer);

              // Dim nodes if blast radius selection is active and this node is not affected
              const isDimmed = Boolean(selectedNode && !isImpacted);

              return (
                <g
                  key={node.id}
                  transform={`translate(${pos.x}, ${pos.y})`}
                  onClick={(e) => {
                    e.stopPropagation();
                    onSelectNode(isSelected ? null : node.id);
                  }}
                  className="cursor-pointer transition-opacity duration-300"
                  style={{ opacity: isDimmed ? 0.25 : 1 }}
                >
                  {/* Node container card */}
                  <rect
                    width="150"
                    height="58"
                    rx="6"
                    fill="#0E1015"
                    stroke={
                      isSelected
                        ? '#FF6B35'
                        : isImpacted
                        ? '#FF6B35'
                        : layerColor
                    }
                    strokeWidth={isSelected ? 2.5 : isImpacted ? 2 : 1.2}
                    className="shadow-md transition-all duration-200 hover:brightness-125"
                  />

                  {/* Top layer bar */}
                  <rect
                    width="150"
                    height="3"
                    rx="1.5"
                    fill={isSelected || isImpacted ? '#FF6B35' : layerColor}
                  />

                  {/* Layer badge label */}
                  <text
                    x="10"
                    y="18"
                    fill={layerColor}
                    fontSize="9"
                    fontWeight="600"
                    fontFamily="JetBrains Mono, monospace"
                    letterSpacing="0.05em"
                  >
                    {(node.layer || 'UNASSIGNED').toUpperCase()}
                  </text>

                  {/* File / Symbol Name */}
                  <text
                    x="10"
                    y="36"
                    fill="#F1F5F9"
                    fontSize="12"
                    fontWeight="bold"
                    fontFamily="Space Grotesk, sans-serif"
                  >
                    {node.name.length > 16 ? node.name.slice(0, 15) + '…' : node.name}
                  </text>

                  {/* Subtitle / path */}
                  <text
                    x="10"
                    y="49"
                    fill="#64748B"
                    fontSize="9"
                    fontFamily="JetBrains Mono, monospace"
                  >
                    {node.id.length > 20 ? '…' + node.id.slice(-18) : node.id}
                  </text>

                  {/* Selection indicator pill */}
                  {isSelected && (
                    <circle cx="138" cy="18" r="4" fill="#FF6B35" />
                  )}
                  {isImpacted && !isSelected && (
                    <circle cx="138" cy="18" r="4" fill="#FF6B35" stroke="#0E1015" />
                  )}
                </g>
              );
            })}
          </g>
        </svg>

        {/* BLAST-RADIUS RADAR HUD OVERLAY */}
        {blastRadius && (
          <div className="absolute top-3 left-3 bg-[#0E1015]/95 border border-[#FF6B35]/50 backdrop-blur-md rounded-[6px] p-2.5 shadow-tactile font-mono text-xs max-w-xs space-y-1.5 pointer-events-none">
            <div className="flex items-center gap-1.5 text-[#FF6B35] font-semibold text-[11px] uppercase tracking-wider">
              <Flame className="w-3.5 h-3.5" />
              <span>DOWNSTREAM BLAST RADIUS</span>
            </div>
            <div className="text-[11px] text-[#F1F5F9] truncate font-medium">
              Target: <span className="text-[#38BDF8]">{blastRadius.target}</span>
            </div>
            <div className="grid grid-cols-2 gap-1.5 pt-1 text-[10px]">
              <div className="bg-[#060709] px-2 py-1 rounded border border-[#1E222D]">
                <span className="text-[#64748B]">Direct:</span>{' '}
                <span className="text-[#00E599] font-bold">
                  {blastRadius.statistics.direct_consumers_count} files
                </span>
              </div>
              <div className="bg-[#060709] px-2 py-1 rounded border border-[#1E222D]">
                <span className="text-[#64748B]">Transitive:</span>{' '}
                <span className="text-[#38BDF8] font-bold">
                  {blastRadius.statistics.transitive_consumers_count} files
                </span>
              </div>
            </div>
            <div className="text-[10px] text-[#94A3B8]">
              Impacts <span className="text-[#FF6B35] font-bold">{blastRadius.statistics.affected_percentage}%</span> of workspace files
            </div>
          </div>
        )}
      </div>

      {/* FOOTER LEGEND */}
      <div className="flex flex-wrap items-center justify-between px-3 py-1.5 bg-[#08090C] border-t border-[#1E222D] text-[11px] font-mono text-[#64748B]">
        <div className="flex items-center gap-3">
          <span className="text-[#94A3B8]">LAYERS:</span>
          <span className="flex items-center gap-1">
            <span className="w-2 h-2 rounded-full bg-[#38BDF8]" />
            <span className="text-[#F1F5F9]">Domain</span>
          </span>
          <span className="flex items-center gap-1">
            <span className="w-2 h-2 rounded-full bg-[#A855F7]" />
            <span className="text-[#F1F5F9]">Application</span>
          </span>
          <span className="flex items-center gap-1">
            <span className="w-2 h-2 rounded-full bg-[#FBBF24]" />
            <span className="text-[#F1F5F9]">Infrastructure</span>
          </span>
          <span className="flex items-center gap-1">
            <span className="w-2 h-2 rounded-full bg-[#00E599]" />
            <span className="text-[#F1F5F9]">UI</span>
          </span>
        </div>

        <div className="flex items-center gap-2">
          <span className="text-[#64748B]">Click any node to calculate blast radius</span>
        </div>
      </div>
    </div>
  );
};
