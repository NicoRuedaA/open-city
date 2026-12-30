"""Lámina de control a escala. Se genera sin escritorio."""

import matplotlib

matplotlib.use('Agg')
import matplotlib.pyplot as plt
from matplotlib.ticker import MaxNLocator


def plot(path, site, x, y, z, cl, report):
    ink, gray = '#132f40', '#486474'
    fig = plt.figure(figsize=(12, 10.5), facecolor='#f6f7f2')
    fig.text(
        0.07,
        0.936,
        site.id.replace('-', ' ').capitalize() + '   /   LiDAR',
        color=ink,
        fontsize=21,
        weight='bold',
    )
    ground = report['ground']
    fig.text(
        0.07,
        0.897,
        f'EPSG:{site.epsg}   ·   Suelo local {ground["p50"]:.3f} m   ·   '
        f'{ground["n"]} puntos de referencia',
        color=gray,
        fontsize=11,
    )
    colors = [(2, '#7697aa', 'Suelo'), (3, '#4d9876', 'Vegetación'), (6, '#bf4c24', 'Edificios')]
    # Igual escala en ambas vistas para seguir una misma vertical de la cubierta.
    ratio = (0.86 * 12) / (0.30 * 10.5)
    span = max((x.max() - x.min() + 2) / ratio, y.max() - y.min() + 2, z.max() - min(0, z.min()) + 2)
    cx = (x.max() + x.min()) / 2
    for index, (axis, ordinate, title) in enumerate(
        (
            ([0.07, 0.527, 0.86, 0.30], y, 'Planta  /  Y local (m)'),
            ([0.07, 0.108, 0.86, 0.30], z, 'Frente  /  altura sobre el suelo (m)'),
        )
    ):
        ax = fig.add_axes(axis)
        ax.set_title(title, loc='left', color=ink, fontsize=12, weight='bold', pad=9)
        cy = (ordinate.max() + (ordinate.min() if index == 0 else min(0, ordinate.min()))) / 2
        ax.set_xlim(cx - ratio * span / 2, cx + ratio * span / 2)
        ax.set_ylim(cy - span / 2, cy + span / 2)
        ax.set_axisbelow(True)
        ax.spines[:].set_visible(False)
        ax.tick_params(length=0, pad=5, colors=gray)
        ax.grid(color='#e4eaeb', linewidth=0.7)
        ax.yaxis.set_major_locator(MaxNLocator(5))
        for code, color, label in colors:
            mask = (cl == code) if code != 3 else ((cl >= 3) & (cl <= 5))
            ax.scatter(x[mask], ordinate[mask], s=3, color=color, alpha=0.72, linewidths=0, label=label)
        if index == 0:
            ax.legend(
                loc='lower right',
                bbox_to_anchor=(1, 1.01),
                ncol=3,
                frameon=False,
                markerscale=4,
                borderaxespad=0,
                labelcolor=ink,
            )
            for name, part in site.parts.items():
                ax.plot(*part.exterior.xy, color=ink, lw=1.35)
                if len(site.parts) <= 6:
                    ax.text(
                        part.centroid.x,
                        part.centroid.y,
                        name,
                        ha='center',
                        color=ink,
                        weight='bold',
                        bbox={'facecolor': 'white', 'alpha': 0.9, 'edgecolor': 'none', 'pad': 3},
                    )
        else:
            ax.axhline(0, color=ink, linewidth=0.9)
            ax.set_xlabel('X local (m)', color=gray)
    fig.text(0.07, 0.023, report['source'], color=gray, fontsize=9)
    fig.savefig(path, dpi=145)
    plt.close(fig)
